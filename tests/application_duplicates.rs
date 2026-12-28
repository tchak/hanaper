use app::http::Notice;
use app::mail::InvitedToApplication;
use app::models::schema::{Audience, Children, Condition, NodeAttributes, NodeId, NodeKind};
use app::models::{
    self, ApplicationAtom, ApplicationChangeset, ApplicationOwnership, ApplicationState, ChangesetKind, Decision,
    FieldKey, Form, Merge, OrganizationMembership, Overlay, Repository, RepositoryState, RowId, RowRef, Shown,
    TeamMembership, User, UserAgent,
};
use laravel::mail;
use laravel::model::{create, update};
use laravel::str::{self, Uuid};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::{after, first, labelled, write_answer};

/// An application whose owner answered everything they are asked: a name, a motto that being discreet
/// hides, and the country of a stay. The reviewers have a visa to answer in each stay, and a score.
struct Fixture {
    manager: User,
    repository: Repository,
    application: models::Application,
    owner: User,
    name: NodeId,
    discreet: NodeId,
    motto: NodeId,
    stays: NodeId,
    country: NodeId,
    visa: NodeId,
    score: NodeId,
    stay: RowId,
}

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

fn field(label: &str, audience: Audience, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience,
        read_only: false,
        condition: None,
        kind,
    }
}

fn text(label: &str, audience: Audience) -> NodeAttributes {
    let kind = NodeKind::Text {
        required: false,
        max_length: None,
    };

    field(label, audience, kind)
}

async fn fixture() -> laravel::Result<Fixture> {
    fixture_of(RepositoryState::Published).await
}

async fn fixture_of(state: RepositoryState) -> laravel::Result<Fixture> {
    let (manager, owner) = (User::factory().create().await?, User::factory().create().await?);
    let mut repository = Repository::factory().with_reviewers().with_form().create().await?;
    let (name, discreet, motto, stays, country, visa, score) = repository
        .edit_schema(|schema| {
            let (everyone, reviewers) = (Audience::Everyone, Audience::Reviewers);
            let name = labelled(schema, "Name");
            let switch = field("Discreet", everyone, NodeKind::Boolean { required: false });
            let discreet = schema.add_node(switch, after(&name))?;
            let motto = NodeAttributes {
                condition: Condition::parse(&json!(["=", format!("node:{discreet}"), false])).ok(),
                ..text("Motto", everyone)
            };
            let motto = schema.add_node(motto, after(&discreet))?;
            let stays = schema.add_node(field("Stays", everyone, NodeKind::Repetition), after(&motto))?;
            let mut inside = first();
            inside.parent = Some(stays.clone());
            let country = schema.add_node(text("Country", everyone), inside)?;
            let mut next = after(&country);
            next.parent = Some(stays.clone());
            let visa = schema.add_node(text("Visa", reviewers), next)?;
            let score = schema.add_node(text("Score", reviewers), after(&stays))?;

            Ok((name, discreet, motto, stays, country, visa, score))
        })
        .await?;
    if state == RepositoryState::Published {
        repository.publish(&manager, &browser()).await?;
    }

    let application = models::Application::start(&repository, &owner).await?;
    write_answer(&application, &owner, &name, json!("Ada")).await?;
    write_answer(&application, &owner, &motto, json!("Onwards")).await?;
    let draft = ApplicationChangeset::draft_of(&application).await?;
    let gone = draft.add_row(&owner, &stays, str::uuid(), "a0".to_owned(), 0).await?;
    let stay = draft.add_row(&owner, &stays, str::uuid(), "a1".to_owned(), 0).await?;
    draft.change_row(&owner, &RowRef::Id(gone), None, Some(true), 0).await?;
    draft
        .write_answer(&owner, &in_row(&country, &stay), Some(json!("Italy")), 0)
        .await?;

    Ok(Fixture {
        manager,
        repository,
        application,
        owner,
        name,
        discreet,
        motto,
        stays,
        country,
        visa,
        score,
        stay,
    })
}

fn in_row(field: &NodeId, row: &RowId) -> FieldKey {
    FieldKey {
        node: field.clone(),
        row: Some(RowRef::Id(row.clone())),
    }
}

fn said(text: &str) -> Option<Shown> {
    Some(Shown::Text(text.to_owned()))
}

impl Fixture {
    fn url(&self) -> String {
        format!("/applications/{}/duplicate", self.application.id)
    }

    /// Takes the application to the state, its reviewers having answered the fields for them only.
    async fn bring_to(&mut self, state: ApplicationState) -> laravel::Result<()> {
        if state == ApplicationState::Draft {
            return Ok(());
        }

        self.application.submit(&self.owner, &browser()).await?;

        let team = self.application.team().first_or_fail().await?;
        let reviewer = User::factory().create().await?;
        create!(TeamMembership {
            team: &team,
            user: &reviewer
        })
        .await?;

        let review = ApplicationChangeset::open(&self.application, ChangesetKind::Review, &reviewer).await?;
        let score = FieldKey {
            node: self.score.clone(),
            row: None,
        };
        for (field, answer) in [(score, "Good"), (in_row(&self.visa, &self.stay), "Needed")] {
            review.write_answer(&reviewer, &field, Some(json!(answer)), 1).await?;
        }
        let merged =
            ApplicationChangeset::merge(&self.application, ChangesetKind::Review, &reviewer, &browser()).await?;
        assert_eq!(merged, Merge::Merged);

        if state == ApplicationState::Submitted {
            return Ok(());
        }

        self.application.start_review(&reviewer, &browser()).await?;

        let decision = match state {
            ApplicationState::Approved => Decision::Approved,
            ApplicationState::Rejected => Decision::Rejected,
            ApplicationState::Dismissed => Decision::Dismissed,
            _ => return Ok(()),
        };

        self.application
            .decide(decision, Some("As agreed."), &reviewer, &browser())
            .await
    }

    async fn co_owner(&self, email: &str) -> laravel::Result<ApplicationOwnership> {
        create!(ApplicationOwnership {
            application: &self.application,
            user: create!(User::factory() { email }).await?
        })
        .await
    }

    /// The application the owner started last.
    async fn duplicate(&self) -> laravel::Result<models::Application> {
        models::Application::with_owner(&self.owner)
            .filter(models::Application::id.ne(self.application.id))
            .sole()
            .await
    }
}

/// What the owners of a draft are shown of it.
async fn view(application: &models::Application) -> laravel::Result<Form> {
    let schema = application.schema().await?;
    let draft = ApplicationChangeset::draft_of(application).await?;

    Ok(Overlay::of(application, &draft, &schema).await?.form())
}

async fn atoms(application: &models::Application) -> laravel::Result<Vec<ApplicationAtom>> {
    ApplicationAtom::query()
        .filter(ApplicationAtom::application_id.eq(application.id))
        .get()
        .await
}

#[laravel::test]
async fn an_application_in_any_state_is_duplicated_into_a_draft_without_what_its_reviewers_answered(
    app: Application,
) -> laravel::Result<()> {
    for state in [
        ApplicationState::Draft,
        ApplicationState::Submitted,
        ApplicationState::UnderReview,
        ApplicationState::Approved,
        ApplicationState::Rejected,
        ApplicationState::Dismissed,
    ] {
        let mut fixture = fixture().await?;
        fixture.bring_to(state).await?;

        app.get(format!("/applications/{}", fixture.application.id))
            .acting_as(&fixture.owner)
            .await
            .assert_inertia()
            .equals("application.state", state)
            .equals("can.duplicate", true);
        app.get(format!("{}/create", fixture.url()))
            .acting_as(&fixture.owner)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Applications/Duplicate")
            .equals("owners", json!([]))
            .equals("has_other_form", false);
        app.post(fixture.url())
            .acting_as(&fixture.owner)
            .json(json!({ "copies_answers": true, "owners": [] }))
            .follow_redirects()
            .await
            .assert_ok()
            .assert_inertia()
            .component("Applications/Show")
            .equals("application.state", ApplicationState::Draft)
            .flash("notice", Notice::ApplicationDuplicated);

        let duplicate = fixture.duplicate().await?;
        assert_eq!(duplicate.repository_id, fixture.repository.id);
        assert_eq!((duplicate.submitted_at, duplicate.team_id), (None, None));
        assert_eq!(duplicate.decided_at, None);

        let form = view(&duplicate).await?;
        assert_eq!(form.value(&fixture.name, None).cloned(), said("Ada"));
        assert_eq!(form.value(&fixture.motto, None).cloned(), said("Onwards"));
        assert_eq!(form.rows(&fixture.stays), std::slice::from_ref(&fixture.stay));
        assert_eq!(
            form.value(&fixture.country, Some(&fixture.stay)).cloned(),
            said("Italy")
        );

        // The name, the motto, the stay and its country.
        let copied = atoms(&duplicate).await?;
        assert_eq!(copied.len(), 4);
        assert!(
            copied
                .iter()
                .all(|atom| atom.node_id != fixture.score && atom.node_id != fixture.visa)
        );

        // The original stays as it was.
        let original = fixture.application.fresh().await?.expect("the original");
        assert_eq!(original.state, state);
    }

    Ok(())
}

#[laravel::test]
async fn a_duplicate_is_written_to_and_submitted_apart_from_its_original(_app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    fixture.bring_to(ApplicationState::Rejected).await?;
    let mut duplicate = fixture.application.duplicate(&fixture.owner, true, &[]).await?;
    let draft = ApplicationChangeset::draft_of(&duplicate).await?;

    // A row that is added has an id that no row of the original had, one deleted there included.
    let added = draft
        .add_row(&fixture.owner, &fixture.stays, str::uuid(), "a2".to_owned(), 0)
        .await?;
    assert_eq!(Some(&added), RowId::nth(2).as_ref());
    draft
        .write_answer(
            &fixture.owner,
            &in_row(&fixture.country, &fixture.stay),
            Some(json!("Norway")),
            0,
        )
        .await?;

    let form = view(&duplicate).await?;
    assert_eq!(form.rows(&fixture.stays), [fixture.stay.clone(), added]);
    assert_eq!(
        form.value(&fixture.country, Some(&fixture.stay)).cloned(),
        said("Norway")
    );

    let original = models::Answers::main(&fixture.application)
        .await?
        .on(&fixture.application.schema().await?);
    assert_eq!(
        original.value(&fixture.country, Some(&fixture.stay)).cloned(),
        said("Italy")
    );

    duplicate.submit(&fixture.owner, &browser()).await?;
    assert_eq!(duplicate.state, ApplicationState::Submitted);

    Ok(())
}

#[laravel::test]
async fn a_duplicate_can_start_empty(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    fixture.bring_to(ApplicationState::Submitted).await?;

    app.post(fixture.url())
        .acting_as(&fixture.owner)
        .json(json!({ "copies_answers": false, "owners": [] }))
        .await
        .assert_redirect();

    let duplicate = fixture.duplicate().await?;
    assert!(atoms(&duplicate).await?.is_empty());
    assert_eq!(duplicate.next_id, 0);

    Ok(())
}

#[laravel::test]
async fn a_duplicate_answers_the_form_as_it_is_published_by_now(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    fixture.bring_to(ApplicationState::Approved).await?;
    fixture
        .repository
        .edit_schema(|schema| schema.remove_node(&fixture.motto, Children::Restrict).map(|_| ()))
        .await?;
    // The name is kept to the reviewers from then on.
    fixture
        .repository
        .edit_schema(|schema| {
            let kept = text("Name", Audience::Reviewers);
            schema.update_node(&fixture.name, kept, None)
        })
        .await?;
    fixture.repository.publish(&fixture.manager, &browser()).await?;

    app.get(format!("{}/create", fixture.url()))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals("has_other_form", true);

    let duplicate = fixture.application.duplicate(&fixture.owner, true, &[]).await?;
    assert_eq!(
        duplicate.repository_revision_id,
        fixture.repository.active_revision_id().await?
    );

    // The stay and its country are all there is left to copy.
    let copied = atoms(&duplicate).await?;
    assert_eq!(copied.len(), 2);
    assert!(
        copied
            .iter()
            .all(|atom| [&fixture.stays, &fixture.country].contains(&&atom.node_id))
    );

    Ok(())
}

#[laravel::test]
async fn what_the_reviewers_answered_is_not_copied_once_its_field_is_for_everyone(
    _app: Application,
) -> laravel::Result<()> {
    let mut fixture = fixture_of(RepositoryState::Draft).await?;
    create!(OrganizationMembership {
        organization_id: fixture.repository.organization_id,
        user: &fixture.owner
    })
    .await?;
    fixture.bring_to(ApplicationState::Submitted).await?;
    // Only the form of a repository that was never published can be changed so.
    fixture
        .repository
        .edit_schema(|schema| schema.update_node(&fixture.score, text("Score", Audience::Everyone), None))
        .await?;

    let duplicate = fixture.application.duplicate(&fixture.owner, true, &[]).await?;

    let form = view(&duplicate).await?;
    assert_eq!(form.value(&fixture.name, None).cloned(), said("Ada"));
    assert_eq!(form.value(&fixture.score, None), None);

    Ok(())
}

#[laravel::test]
async fn an_answer_that_the_form_hides_is_not_copied(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    write_answer(&fixture.application, &fixture.owner, &fixture.discreet, json!(true)).await?;

    let duplicate = fixture.application.duplicate(&fixture.owner, true, &[]).await?;

    let form = view(&duplicate).await?;
    assert_eq!(form.value(&fixture.discreet, None).cloned(), Some(Shown::Boolean(true)));
    assert_eq!(form.value(&fixture.motto, None), None);

    Ok(())
}

#[laravel::test]
async fn the_owners_who_are_kept_are_invited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let fixture = fixture().await?;
    let kept = fixture.co_owner("grace@example.com").await?;
    let left_out = fixture.co_owner("alan@example.com").await?;

    app.get(format!("{}/create", fixture.url()))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals(
            "owners",
            json!([
                { "id": kept.id, "email": "grace@example.com" },
                { "id": left_out.id, "email": "alan@example.com" },
            ]),
        );
    app.post(fixture.url())
        .acting_as(&fixture.owner)
        .json(json!({ "copies_answers": true, "owners": [kept.id] }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::ApplicationDuplicatedWithOwners);

    // Nobody owns it but whoever started it, until they accept.
    let duplicate = fixture.duplicate().await?;
    let owners = duplicate.ownerships().pluck(ApplicationOwnership::user_id).await?;
    assert_eq!(owners, [fixture.owner.id]);
    app.assert_database_count("application_invitations", 1).await;
    app.assert_database_has(
        "application_invitations",
        json!({
            "application_id": duplicate.id,
            "email": "grace@example.com",
            "invited_by_id": fixture.owner.id,
        }),
    )
    .await;
    mail.assert_queued_times::<InvitedToApplication>(1);
    mail.assert_queued_where::<InvitedToApplication>(|queued| queued.has_to("grace@example.com"));

    Ok(())
}

#[laravel::test]
async fn only_the_other_owners_can_be_kept(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let fixture = fixture().await?;
    let own = fixture.application.ownerships().first_or_fail().await?;
    let left = fixture.co_owner("grace@example.com").await?;
    let id = left.id;
    left.delete().await?;

    for owner in [own.id, id, str::uuid()] {
        refuse_owner(&app, &fixture, owner).await;
    }

    // Whoever hasn't confirmed their address invites nobody, but starts a draft all the same.
    let other = fixture.co_owner("alan@example.com").await?;
    let mut owner = fixture.owner.clone();
    update!(owner {
        email_verified_at: None::<laravel::time::Timestamp>
    })
    .await?;
    app.get(format!("{}/create", fixture.url()))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("owners", Value::Array(Vec::new()));
    app.post(fixture.url())
        .acting_as(&owner)
        .json(json!({ "copies_answers": true, "owners": [other.id] }))
        .await
        .assert_invalid(&["owners"]);
    app.assert_database_count("applications", 1).await;
    app.post(fixture.url())
        .acting_as(&owner)
        .json(json!({ "copies_answers": true, "owners": [] }))
        .await
        .assert_redirect();

    app.assert_database_count("applications", 2).await;
    mail.assert_nothing_sent();

    Ok(())
}

async fn refuse_owner(app: &Application, fixture: &Fixture, owner: Uuid) {
    app.post(fixture.url())
        .acting_as(&fixture.owner)
        .json(json!({ "copies_answers": true, "owners": [owner] }))
        .await
        .assert_invalid(&["owners"]);
}

#[laravel::test]
async fn an_application_is_duplicated_by_its_owners_while_its_repository_is_open(
    app: Application,
) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let sent = json!({ "copies_answers": true, "owners": [] });

    app.get(format!("{}/create", fixture.url()))
        .acting_as(&fixture.manager)
        .await
        .assert_not_found();
    app.post(fixture.url())
        .acting_as(&fixture.manager)
        .json(sent.clone())
        .await
        .assert_not_found();

    fixture.repository.close(&fixture.manager, &browser()).await?;
    assert_eq!(fixture.repository.state, RepositoryState::Closed);

    app.get(format!("/applications/{}", fixture.application.id))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals("can.duplicate", false);
    app.get(format!("{}/create", fixture.url()))
        .acting_as(&fixture.owner)
        .await
        .assert_forbidden();
    app.post(fixture.url())
        .acting_as(&fixture.owner)
        .json(sent)
        .await
        .assert_forbidden();

    app.assert_database_count("applications", 1).await;

    Ok(())
}
