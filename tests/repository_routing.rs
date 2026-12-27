use app::http::Notice;
use app::http::handlers::repositories;
use app::models::schema::{Audience, Condition, NodeAttributes, NodeId, NodeKind, Unit};
use app::models::{
    self, ApplicationChangeset, ChangesetKind, FieldKey, HistoryEvent, Merge, OnSubmission, Organization, Reader,
    Repository, Team, TeamMembership, User, UserAgent,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

use support::{after, labelled, write_answer};

/// A repository whose form asks for a name, an age, and a score to its reviewers. Its default team
/// is `generalists`, and it has two others, each with a member.
pub struct Fixture {
    pub manager: User,
    pub organization: Organization,
    pub repository: Repository,
    pub name: NodeId,
    pub age: NodeId,
    pub score: NodeId,
    pub juniors: Team,
    pub seniors: Team,
}

pub fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

fn number(label: &str, audience: Audience, unit: Option<Unit>) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience,
        read_only: false,
        condition: None,
        kind: NodeKind::Integer {
            required: false,
            positive: false,
            min: None,
            max: None,
            unit,
        },
    }
}

pub async fn team(organization: &Organization, name: &str) -> laravel::Result<Team> {
    let member = User::factory().create().await?;

    create!(Team::factory().with_member(&member) { organization, name }).await
}

async fn draft() -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory().with_form() { organization: &organization }).await?;
    let (name, age, score) = repository
        .edit_schema(|schema| {
            let name = labelled(schema, "Name");
            let age = schema.add_node(number("Age", Audience::Everyone, None), after(&name))?;
            let score = schema.add_node(number("Score", Audience::Reviewers, None), after(&age))?;

            Ok((name, age, score))
        })
        .await?;
    let (juniors, seniors) = (
        team(&organization, "Juniors").await?,
        team(&organization, "Seniors").await?,
    );

    repository.assign(&team(&organization, "Generalists").await?).await?;
    repository.assign(&juniors).await?;
    repository.assign(&seniors).await?;

    Ok(Fixture {
        manager,
        organization,
        repository: repository.fresh().await?.unwrap(),
        name,
        age,
        score,
        juniors,
        seniors,
    })
}

/// The same once it is published.
pub async fn published() -> laravel::Result<Fixture> {
    let mut fixture = draft().await?;
    fixture.repository.publish(&fixture.manager, &browser()).await?;

    Ok(fixture)
}

impl Fixture {
    fn teams(&self) -> String {
        format!("/repositories/{}/teams", self.repository.id)
    }

    fn rule(&self, team: &Team) -> String {
        format!("{}/{}/routing-rule", self.teams(), team.id)
    }

    pub fn on_age(&self, operator: &str, age: i64) -> Value {
        json!([operator, format!("node:{}", self.age), age])
    }

    pub async fn send(&self, team: &Team, condition: Value) -> laravel::Result<()> {
        let condition = Condition::parse(&condition).unwrap();

        self.repository.set_routing_rule(team, condition).await
    }

    async fn conditions(&self) -> laravel::Result<Vec<(String, Value)>> {
        let rules = self.repository.rules_in_order().await?;

        Ok(rules
            .iter()
            .map(|rule| (rule.team.name.clone(), serde_json::to_value(&rule.condition).unwrap()))
            .collect())
    }

    async fn started(&self, age: Option<i64>) -> laravel::Result<(models::Application, User)> {
        let owner = User::factory().create().await?;
        let application = models::Application::start(&self.repository, &owner).await?;

        write_answer(&application, &owner, &self.name, json!("Ada")).await?;
        if let Some(age) = age {
            write_answer(&application, &owner, &self.age, json!(age)).await?;
        }

        Ok((application, owner))
    }

    pub async fn submitted(&self, age: Option<i64>) -> laravel::Result<(models::Application, User)> {
        let (mut application, owner) = self.started(age).await?;
        application.submit(&owner, &browser()).await?;

        Ok((application, owner))
    }

    pub async fn correct(
        &self,
        application: &models::Application,
        kind: ChangesetKind,
        editor: &User,
        age: i64,
    ) -> laravel::Result<()> {
        let field = FieldKey {
            node: self.age.clone(),
            row: None,
        };

        ApplicationChangeset::open(application, kind, editor)
            .await?
            .write_answer(editor, &field, Some(json!(age)), 1)
            .await?;
        let merge = ApplicationChangeset::merge(application, kind, editor, &browser()).await?;
        assert_eq!(merge, Merge::Merged);

        Ok(())
    }
}

pub async fn team_of(application: &models::Application) -> laravel::Result<String> {
    let mut application = application.fresh().await?.unwrap();
    application.load(models::Application::team).await?;

    Ok(application.team.as_ref().unwrap().name.clone())
}

pub async fn member_of(team: &Team) -> laravel::Result<User> {
    let membership = team.memberships().first_or_fail().await?;

    User::find_or_fail(membership.user_id).await
}

#[laravel::test]
async fn managers_give_a_team_a_condition(app: Application) -> laravel::Result<()> {
    let fixture = published().await?;

    app.get(format!("{}/edit", fixture.rule(&fixture.juniors)))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/RoutingRule")
        .equals("team.name", "Juniors")
        .equals("condition", Value::Null)
        // Neither the name, which is a text, nor the score, which is for the reviewers.
        .equals("sources", json!([fixture.age]));

    app.put(fixture.rule(&fixture.juniors))
        .acting_as(&fixture.manager)
        .json(json!({ "condition": fixture.on_age("<", 30) }))
        .await
        .assert_redirect_to_route(repositories::teams::index, &fixture.repository);
    app.put(fixture.rule(&fixture.seniors))
        .acting_as(&fixture.manager)
        .json(json!({ "condition": fixture.on_age(">", 20) }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::RoutingRuleSaved)
        .has_count("routing_rules", 2)
        .equals("routing_rules.0.team.name", "Juniors")
        .equals("routing_rules.0.condition.sources.0.label", "Age")
        .equals("routing_rules.0.issue", Value::Null)
        .equals("routing_rules.0.overlapped_by", json!([]))
        .equals("routing_rules.1.overlapped_by", json!(["Juniors"]))
        .equals("has_unchecked_overlaps", false);

    // Given another, it keeps its place.
    app.put(fixture.rule(&fixture.juniors))
        .acting_as(&fixture.manager)
        .json(json!({ "condition": fixture.on_age("<=", 20) }))
        .follow_redirects()
        .await
        .assert_inertia()
        .equals("routing_rules.0.team.name", "Juniors")
        .equals("routing_rules.1.overlapped_by", json!([]));

    app.put(format!("{}/position", fixture.rule(&fixture.seniors)))
        .acting_as(&fixture.manager)
        .json(json!({ "position": 0 }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::RoutingRuleMoved)
        .equals("routing_rules.0.team.name", "Seniors");

    app.delete(fixture.rule(&fixture.seniors))
        .acting_as(&fixture.manager)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::RoutingRuleRemoved)
        .has_count("routing_rules", 1);

    Ok(())
}

#[laravel::test]
async fn only_managers_say_where_applications_go(app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    let reviewer = member_of(&fixture.juniors).await?;
    let rule = fixture.rule(&fixture.juniors);

    app.get(format!("{rule}/edit"))
        .acting_as(&reviewer)
        .await
        .assert_not_found();
    app.put(rule.as_str())
        .acting_as(&reviewer)
        .json(json!({ "condition": fixture.on_age("<", 30) }))
        .await
        .assert_not_found();
    app.put(format!("{rule}/position"))
        .acting_as(&reviewer)
        .json(json!({ "position": 0 }))
        .await
        .assert_not_found();
    app.delete(rule.as_str()).acting_as(&reviewer).await.assert_not_found();

    // Nor is a team of another repository one to send them to.
    let other = team(&fixture.organization, "Others").await?;
    app.get(format!("{}/edit", fixture.rule(&other)))
        .acting_as(&fixture.manager)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_condition_that_does_not_fit_the_form_is_refused(app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    let node = |id: &NodeId| format!("node:{id}");

    for (condition, field) in [
        (json!(["present?", node(&fixture.name)]), "condition.0"),
        (
            json!(["and", fixture.on_age(">", 3), ["=", node(&fixture.score), 3]]),
            "condition.1",
        ),
        (json!([">", node(&fixture.age)]), "condition.0"),
        (
            json!(["and", fixture.on_age(">", 30), fixture.on_age("<", 20)]),
            "condition",
        ),
        (json!(["nope"]), "condition"),
    ] {
        app.put(fixture.rule(&fixture.juniors))
            .acting_as(&fixture.manager)
            .json(json!({ "condition": condition }))
            .await
            .assert_invalid(&[field]);
    }

    assert_eq!(fixture.conditions().await?, []);

    Ok(())
}

#[laravel::test]
async fn an_application_goes_to_the_team_of_the_first_condition_it_meets(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    fixture.send(&fixture.seniors, fixture.on_age(">", 20)).await?;

    for (age, team) in [
        (Some(10), "Juniors"),
        (Some(25), "Juniors"),
        (Some(60), "Seniors"),
        (None, "Generalists"),
    ] {
        let (application, _) = fixture.submitted(age).await?;

        assert_eq!(team_of(&application).await?, team, "{age:?}");
    }

    fixture.repository.move_routing_rule(&fixture.seniors, 0).await?;
    let (application, _) = fixture.submitted(Some(25)).await?;
    assert_eq!(team_of(&application).await?, "Seniors");

    Ok(())
}

#[laravel::test]
async fn an_answer_that_is_no_longer_shown_sends_an_application_nowhere(_app: Application) -> laravel::Result<()> {
    let fixture = draft().await?;
    let mut age = number("Age", Audience::Everyone, None);
    age.condition = Some(Condition::parse(&json!(["blank?", format!("node:{}", fixture.name)])).unwrap());
    fixture
        .repository
        .edit_schema(|schema| schema.update_node(&fixture.age, age, None))
        .await?;
    let mut repository = fixture.repository.fresh().await?.unwrap();
    repository.publish(&fixture.manager, &browser()).await?;
    let fixture = Fixture { repository, ..fixture };
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    let owner = User::factory().create().await?;
    let mut application = models::Application::start(&fixture.repository, &owner).await?;

    write_answer(&application, &owner, &fixture.age, json!(10)).await?;
    write_answer(&application, &owner, &fixture.name, json!("Ada")).await?;
    application.submit(&owner, &browser()).await?;

    assert_eq!(team_of(&application).await?, "Generalists");

    Ok(())
}

#[laravel::test]
async fn what_an_owner_corrects_takes_the_application_to_another_team(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    fixture.send(&fixture.seniors, fixture.on_age(">=", 30)).await?;

    let (application, owner) = fixture.submitted(Some(10)).await?;
    let junior = member_of(&fixture.juniors).await?;
    let both = User::factory().create().await?;
    for team in [&fixture.juniors, &fixture.seniors] {
        create!(TeamMembership { team, user: &both }).await?;
    }
    for reviewer in [&junior, &both] {
        ApplicationChangeset::open(&application, ChangesetKind::Review, reviewer).await?;
    }

    fixture
        .correct(&application, ChangesetKind::OwnerCorrection, &owner, 40)
        .await?;

    let application = application.fresh().await?.unwrap();
    assert_eq!(team_of(&application).await?, "Seniors");
    assert!(!application.is_reviewed_by(&junior).await?);
    // What was open goes with the access to the application.
    let open = async |user: &User| ApplicationChangeset::open_of(&application, ChangesetKind::Review, user).await;
    assert!(open(&junior).await?.is_none());
    assert!(open(&both).await?.is_some());

    let teams = async |reader: Reader| {
        let history = application.history(reader).await?;
        let sent = history.into_iter().filter_map(|entry| match entry.event {
            HistoryEvent::StateChange { team, .. } | HistoryEvent::Correction { team, .. } => Some(team),
            _ => None,
        });

        Ok::<_, laravel::Error>(sent.collect::<Vec<_>>())
    };
    assert_eq!(
        teams(Reader::Reviewer).await?,
        [Some("Juniors".to_owned()), Some("Seniors".to_owned())]
    );
    assert_eq!(teams(Reader::Applicant).await?, [None, None]);

    Ok(())
}

#[laravel::test]
async fn a_correction_that_meets_no_condition_takes_the_application_to_the_default_team(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    let (application, owner) = fixture.submitted(Some(10)).await?;

    fixture
        .correct(&application, ChangesetKind::OwnerCorrection, &owner, 40)
        .await?;

    assert_eq!(team_of(&application).await?, "Generalists");

    Ok(())
}

#[laravel::test]
async fn what_a_reviewer_corrects_leaves_the_application_with_their_team(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    let (application, _) = fixture.submitted(Some(10)).await?;
    let junior = member_of(&fixture.juniors).await?;

    fixture
        .correct(&application, ChangesetKind::ReviewerCorrection, &junior, 40)
        .await?;

    assert_eq!(team_of(&application).await?, "Juniors");
    // It went there once, as it was submitted.
    assert_eq!(application.handovers().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn without_conditions_a_corrected_application_stays_with_its_team(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    let (application, owner) = fixture.submitted(Some(10)).await?;
    fixture.repository.make_default(&fixture.seniors).await?;

    fixture
        .correct(&application, ChangesetKind::OwnerCorrection, &owner, 40)
        .await?;

    assert_eq!(team_of(&application).await?, "Generalists");

    Ok(())
}

#[laravel::test]
async fn an_application_that_is_approved_at_once_still_goes_to_its_team(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    fixture.repository.set_on_submission(OnSubmission::Approve).await?;

    let (application, _) = fixture.submitted(Some(10)).await?;

    assert_eq!(application.state, models::ApplicationState::Approved);
    assert_eq!(team_of(&application).await?, "Juniors");

    Ok(())
}

#[laravel::test]
async fn a_form_that_a_condition_does_not_fit_is_not_published(app: Application) -> laravel::Result<()> {
    let mut fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    let age = fixture.age.clone();
    fixture
        .repository
        .edit_schema(|schema| schema.remove_node(&age, Default::default()))
        .await?;

    app.get(format!("/repositories/{}/publication/create", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can.publish", false)
        .has_count("routing_issues", 1)
        .equals("routing_issues.0.team.name", "Juniors")
        .equals("routing_issues.0.issue", "broken");
    assert!(fixture.repository.publish(&fixture.manager, &browser()).await.is_err());

    // The form that applications are answering still has it.
    let (application, _) = fixture.submitted(Some(10)).await?;
    assert_eq!(team_of(&application).await?, "Juniors");

    fixture.repository.remove_routing_rule(&fixture.juniors).await?;
    fixture.repository.publish(&fixture.manager, &browser()).await?;

    Ok(())
}

#[laravel::test]
async fn conditions_follow_the_form_as_it_is_published(_app: Application) -> laravel::Result<()> {
    let mut fixture = draft().await?;
    let age = fixture.age.clone();
    let count_in = async |repository: &Repository, unit: Unit| {
        repository
            .edit_schema(|schema| schema.update_node(&age, number("Age", Audience::Everyone, Some(unit)), None))
            .await
    };
    count_in(&fixture.repository, Unit::Kilometre).await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 3)).await?;

    // Until it is published, the form that is prepared is the one that is answered.
    count_in(&fixture.repository, Unit::Metre).await?;
    assert_eq!(
        fixture.conditions().await?,
        [("Juniors".to_owned(), fixture.on_age("<", 3000))]
    );

    fixture.repository.publish(&fixture.manager, &browser()).await?;
    count_in(&fixture.repository, Unit::Kilometre).await?;
    assert_eq!(
        fixture.conditions().await?,
        [("Juniors".to_owned(), fixture.on_age("<", 3000))]
    );

    fixture.repository.publish(&fixture.manager, &browser()).await?;
    assert_eq!(
        fixture.conditions().await?,
        [("Juniors".to_owned(), fixture.on_age("<", 3))]
    );

    Ok(())
}

#[laravel::test]
async fn a_team_with_a_condition_keeps_a_member(app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    let empty = create!(Team::factory() { organization: &fixture.organization }).await?;
    fixture.repository.assign(&empty).await?;

    app.put(fixture.rule(&empty))
        .acting_as(&fixture.manager)
        .json(json!({ "condition": fixture.on_age("<", 30) }))
        .await
        .assert_conflict();

    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    let last = fixture.juniors.memberships().first_or_fail().await?;
    let refused = fixture.juniors.remove_member(last.clone()).await;
    assert!(refused.is_err());

    fixture.repository.remove_routing_rule(&fixture.juniors).await?;
    fixture.juniors.remove_member(last).await?;

    // A draft takes a team that nobody belongs to yet, but isn't published with it.
    let mut other = draft().await?;
    let empty = create!(Team::factory() { organization: &other.organization }).await?;
    other.repository.assign(&empty).await?;
    other.send(&empty, other.on_age("<", 30)).await?;
    let publication = other.repository.publication().await?;
    assert_eq!(publication.teams_without_members.len(), 1);
    assert!(other.repository.publish(&other.manager, &browser()).await.is_err());

    Ok(())
}

#[laravel::test]
async fn a_condition_goes_with_the_assignment_of_its_team(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;

    fixture.repository.unassign(&fixture.juniors).await?;

    assert_eq!(fixture.conditions().await?, []);

    Ok(())
}

#[laravel::test]
async fn conditions_keep_their_order_once_a_team_is_unassigned(_app: Application) -> laravel::Result<()> {
    let fixture = published().await?;
    let triage = team(&fixture.organization, "Triage").await?;
    let seniors_then_juniors = async |juniors: Value| -> laravel::Result<()> {
        assert_eq!(
            fixture.conditions().await?,
            [
                ("Seniors".to_owned(), fixture.on_age(">", 20)),
                ("Juniors".to_owned(), juniors)
            ]
        );

        Ok(())
    };

    // A new one comes after the others, though its team is older than theirs.
    fixture.repository.assign(&triage).await?;
    fixture.send(&triage, fixture.on_age("<", 10)).await?;
    fixture.send(&fixture.seniors, fixture.on_age(">", 20)).await?;
    fixture.repository.unassign(&triage).await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 30)).await?;
    seniors_then_juniors(fixture.on_age("<", 30)).await?;

    // Given another, it keeps its place.
    fixture.repository.assign(&triage).await?;
    fixture.send(&triage, fixture.on_age("<", 10)).await?;
    fixture.repository.move_routing_rule(&triage, 0).await?;
    fixture.repository.unassign(&triage).await?;
    fixture.send(&fixture.juniors, fixture.on_age("<", 40)).await?;
    seniors_then_juniors(fixture.on_age("<", 40)).await?;

    Ok(())
}
