use app::http::Notice;
use app::models::schema::{Audience, Condition, NodeAttributes, NodeId, NodeKind, Position};
use app::models::{
    self, Answers, ApplicationAtom, ApplicationChangeset, ApplicationDocument, ApplicationState, ChangesetKind,
    Decision, FieldKey, Form, Reader, Repository, RepositoryView, RowId, RowRef, TeamMembership, User, UserAgent,
    ViewColumn, ViewColumns,
};
use laravel::model::{create, update};
use laravel::str;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

use support::labelled;

struct Fields {
    /// For everyone, like the children.
    name: NodeId,
    children: NodeId,
    child: NodeId,
    /// For the reviewers only, in each of the children.
    remark: NodeId,
    /// For the reviewers only: required, and 10 at most.
    score: NodeId,
    /// For the reviewers only.
    flagged: NodeId,
    /// Shown once the application is flagged.
    why: NodeId,
    /// A repetition for the reviewers only.
    visits: NodeId,
    visit: NodeId,
}

/// An application of Ada, with two children, submitted to the team of two reviewers.
struct Fixture {
    application: models::Application,
    owner: User,
    reviewer: User,
    another: User,
    membership: TeamMembership,
    repository: Repository,
    fields: Fields,
    byron: RowId,
    annabella: RowId,
}

async fn fixture() -> laravel::Result<Fixture> {
    let owner = User::factory().create().await?;
    let mut repository = Repository::factory().with_reviewers().with_form().create().await?;

    let fields = repository
        .edit_schema(|schema| {
            let name = labelled(schema, "Name");
            let on_page = |after: &NodeId| Position {
                parent: Some(support::page()),
                after: Some(after.clone()),
            };
            let within = |parent: &NodeId, after: Option<&NodeId>| Position {
                parent: Some(parent.clone()),
                after: after.cloned(),
            };
            let children = schema.add_node(everyone("Children", NodeKind::Repetition), on_page(&name))?;
            let child = schema.add_node(everyone("First name", text()), within(&children, None))?;
            let remark = schema.add_node(reviewers("Remark", text()), within(&children, Some(&child)))?;
            let score = schema.add_node(
                reviewers(
                    "Score",
                    NodeKind::Integer {
                        required: true,
                        positive: false,
                        min: None,
                        max: Some(10),
                        unit: None,
                    },
                ),
                on_page(&children),
            )?;
            let flagged = schema.add_node(
                reviewers("Flagged", NodeKind::Boolean { required: false }),
                on_page(&score),
            )?;
            let why = schema.add_node(
                NodeAttributes {
                    condition: Condition::parse(&json!(["=", format!("node:{flagged}"), true])).ok(),
                    ..reviewers("Why", text())
                },
                on_page(&flagged),
            )?;
            let visits = schema.add_node(reviewers("Visits", NodeKind::Repetition), on_page(&why))?;
            let visit = schema.add_node(reviewers("Report", text()), within(&visits, None))?;

            Ok(Fields {
                name,
                children,
                child,
                remark,
                score,
                flagged,
                why,
                visits,
                visit,
            })
        })
        .await?;
    repository.publish(&User::factory().create().await?, &browser()).await?;

    let mut application = models::Application::start(&repository, &owner).await?;
    let draft = ApplicationChangeset::draft_of(&application).await?;
    draft
        .write_answer(&owner, &key(&fields.name, None), Some(json!("Ada")), 0)
        .await?;
    let mut rows = Vec::new();
    for (name, position) in [("Byron", "a0"), ("Annabella", "a1")] {
        let row = draft
            .add_row(&owner, &fields.children, str::uuid(), position.to_owned(), 0)
            .await?;
        draft
            .write_answer(&owner, &key(&fields.child, Some(&row)), Some(json!(name)), 0)
            .await?;
        rows.push(row);
    }
    application.submit(&owner, &browser()).await?;

    let team = application.team().first_or_fail().await?;
    let (reviewer, another) = (User::factory().create().await?, User::factory().create().await?);
    let membership = create!(TeamMembership {
        team: &team,
        user: &reviewer
    })
    .await?;
    create!(TeamMembership {
        team: &team,
        user: &another
    })
    .await?;
    let annabella = rows.pop().expect("two rows");
    let byron = rows.pop().expect("two rows");

    Ok(Fixture {
        application,
        owner,
        reviewer,
        another,
        membership,
        repository,
        fields,
        byron,
        annabella,
    })
}

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

fn everyone(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn reviewers(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        audience: Audience::Reviewers,
        ..everyone(label, kind)
    }
}

fn text() -> NodeKind {
    NodeKind::Text {
        required: false,
        max_length: None,
    }
}

fn key(field: &NodeId, row: Option<&RowId>) -> FieldKey {
    FieldKey {
        node: field.clone(),
        row: row.cloned().map(RowRef::Id),
    }
}

impl Fixture {
    /// The address of the application for its reviewers.
    fn path(&self, rest: &str) -> String {
        format!(
            "/repositories/{}/applications/{}{rest}",
            self.repository.id, self.application.id
        )
    }

    async fn open(&self, app: &Application, reviewer: &User) {
        app.post(self.path("/assessment"))
            .acting_as(reviewer)
            .await
            .assert_redirect_to(self.path("/assessment"));
    }

    async fn write(&self, app: &Application, reviewer: &User, key: &str, value: Value, sequence: i32) -> TestResponse {
        app.put(self.path(&format!("/assessment/answers/{key}")))
            .acting_as(reviewer)
            .header("accept", "application/json")
            .json(json!({ "value": value, "sequence": sequence }))
            .await
    }

    async fn submit(&self, app: &Application, reviewer: &User) -> TestResponse {
        app.post(self.path("/assessment/merge"))
            .acting_as(reviewer)
            .from(&self.path("/assessment"))
            .await
    }

    /// Answers the field from the latest version, and submits it.
    async fn assessed(&self, app: &Application, reviewer: &User, key: &str, value: Value) -> laravel::Result<()> {
        let sequence = self.main().await?.sequence();
        self.open(app, reviewer).await;
        self.write(app, reviewer, key, value, sequence)
            .await
            .assert_no_content();
        self.submit(app, reviewer).await.assert_redirect_to(self.path(""));

        Ok(())
    }

    /// Deletes the row as the owner, and sends it.
    async fn delete_row_as_owner(&self, row: &RowId, sequence: i32) -> laravel::Result<models::Merge> {
        let kind = ChangesetKind::OwnerCorrection;
        let correction = ApplicationChangeset::open(&self.application, kind, &self.owner).await?;
        correction
            .change_row(&self.owner, &RowRef::Id(row.clone()), None, Some(true), sequence)
            .await?;

        ApplicationChangeset::merge(&self.application, kind, &self.owner, &browser()).await
    }

    async fn main(&self) -> laravel::Result<Form> {
        let application = self.application.fresh().await?.expect("the application exists");

        Ok(Answers::main(&application).await?.on(&application.schema().await?))
    }

    async fn answer(&self, field: &NodeId, row: Option<&RowId>) -> laravel::Result<Option<String>> {
        Ok(self
            .main()
            .await?
            .value(field, row)
            .and_then(|shown| shown.written(None)))
    }

    async fn reviews(&self) -> laravel::Result<Vec<ApplicationChangeset>> {
        ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(self.application.id))
            .filter(ApplicationChangeset::kind.eq(ChangesetKind::Review))
            .order_by(ApplicationChangeset::sequence)
            .get()
            .await
    }
}

#[laravel::test]
async fn reviewers_answer_the_fields_for_them_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = &fixture.reviewer;
    let Fields {
        name,
        remark,
        score,
        visits,
        visit,
        ..
    } = &fixture.fields;

    // Without a review open, there is only the application to show.
    app.get(fixture.path("/assessment"))
        .acting_as(reviewer)
        .await
        .assert_redirect_to(fixture.path(""));
    // It is opened where the reviewer is, and a second press goes on with it.
    for _ in 0..2 {
        app.post(fixture.path(&format!("/assessment?page=page&card={score}")))
            .acting_as(reviewer)
            .await
            .assert_redirect_to(fixture.path(&format!("/assessment?page=page&card={score}")));
    }
    assert_eq!(fixture.reviews().await?.len(), 1);

    let in_row = format!("{remark}:{}", fixture.byron);
    for (key, value) in [(score.as_str(), json!(7)), (&in_row, json!("A poet"))] {
        fixture.write(&app, reviewer, key, value, 1).await.assert_no_content();
    }
    let response = app
        .post(fixture.path("/assessment/rows"))
        .acting_as(reviewer)
        .header("accept", "application/json")
        .json(json!({ "repetition": visits, "lid": str::uuid(), "position": "a0", "sequence": 1 }))
        .await;
    response.assert_ok();
    let added: Value = response.json();
    let first: RowId = serde_json::from_value(added["id"].clone())?;
    fixture
        .write(&app, reviewer, &format!("{visit}:{first}"), json!("All well"), 1)
        .await
        .assert_no_content();

    app.get(fixture.path("/assessment"))
        .acting_as(reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Application")
        .equals("assessment.main.sequence", 1)
        .equals(&format!("assessment.answers.values.{score}.value"), 7)
        .equals(&format!("assessment.answers.values.{name}.value"), "Ada")
        .has_count(&format!("assessment.answers.rows.{visits}"), 1)
        .has_count("assessment.conflicts", 0);

    // Nobody else sees it until it is submitted.
    for viewer in [reviewer, &fixture.another] {
        app.get(fixture.path(""))
            .acting_as(viewer)
            .await
            .assert_inertia()
            .equals("assessment", Value::Null)
            .equals("has_assessment", viewer.id == reviewer.id)
            .satisfies("form.answers.values", |values: Value| {
                values.get(score.as_str()).is_none()
            });
    }

    let submitted = fixture.submit(&app, reviewer).await;
    submitted.assert_redirect_to(fixture.path(""));
    app.get(fixture.path(""))
        .acting_as(&fixture.another)
        .await
        .assert_inertia()
        .equals(&format!("form.answers.values.{score}.value"), 7)
        // It is no change to what the owners submitted.
        .equals("application.changed_since_submitted", false);
    app.get(fixture.path(""))
        .acting_as(reviewer)
        .with_cookies_from(&submitted)
        .await
        .assert_inertia()
        .flash("notice", Notice::AssessmentSubmitted)
        .equals("has_assessment", false);

    let [review] = &fixture.reviews().await?[..] else {
        panic!("one review");
    };
    assert_eq!(review.sequence, Some(2));
    assert_eq!(review.author_id, Some(reviewer.id));

    // The owners see nothing of it.
    app.get(format!("/applications/{}", fixture.application.id))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .satisfies("form", |form: Value| {
            let form = form.to_string();

            !form.contains(score.as_str()) && !form.contains("A poet") && !form.contains("All well")
        });

    Ok(())
}

#[laravel::test]
async fn a_review_only_writes_to_the_fields_for_the_reviewers(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = &fixture.reviewer;
    let Fields {
        name, children, child, ..
    } = &fixture.fields;
    fixture.open(&app, reviewer).await;

    for key in [name.to_string(), format!("{child}:{}", fixture.byron)] {
        fixture
            .write(&app, reviewer, &key, json!("Eve"), 1)
            .await
            .assert_status(410);
    }
    // Nor to the rows of a repetition for everyone.
    app.post(fixture.path("/assessment/rows"))
        .acting_as(reviewer)
        .header("accept", "application/json")
        .json(json!({ "repetition": children, "lid": str::uuid(), "position": "a5", "sequence": 1 }))
        .await
        .assert_status(410);
    for change in [
        json!({ "deleted": true, "sequence": 1 }),
        json!({ "position": "a5", "sequence": 1 }),
    ] {
        app.put(fixture.path(&format!("/assessment/rows/{}", fixture.byron)))
            .acting_as(reviewer)
            .header("accept", "application/json")
            .json(change)
            .await
            .assert_status(410);
    }

    Ok(())
}

#[laravel::test]
async fn a_review_is_held_to_what_it_changes_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = &fixture.reviewer;
    let Fields {
        score, flagged, why, ..
    } = &fixture.fields;

    // The score has to be answered, but not for a review to be submitted.
    fixture.assessed(&app, reviewer, flagged.as_str(), json!(true)).await?;

    fixture.open(&app, reviewer).await;
    fixture
        .write(&app, reviewer, score.as_str(), json!(11), 2)
        .await
        .assert_no_content();
    let refused = fixture.submit(&app, reviewer).await;
    refused.assert_redirect_to(fixture.path("/assessment"));
    refused.assert_redirect_back_with_errors(&[score.as_str()]);
    fixture
        .write(&app, reviewer, score.as_str(), json!(9), 2)
        .await
        .assert_no_content();
    fixture
        .write(&app, reviewer, why.as_str(), json!("Too good"), 2)
        .await
        .assert_no_content();
    fixture
        .submit(&app, reviewer)
        .await
        .assert_redirect_to(fixture.path(""));
    assert_eq!(fixture.answer(why, None).await?, Some("Too good".to_owned()));

    // What it hides is cleared, and nothing of the form is.
    fixture.assessed(&app, reviewer, flagged.as_str(), json!(false)).await?;
    fixture.assessed(&app, reviewer, flagged.as_str(), json!(true)).await?;
    assert_eq!(fixture.answer(why, None).await?, None);
    assert_eq!(
        fixture.answer(&fixture.fields.name, None).await?,
        Some("Ada".to_owned())
    );

    // One that changes nothing leaves nothing.
    fixture.open(&app, reviewer).await;
    fixture
        .submit(&app, reviewer)
        .await
        .assert_redirect_to(fixture.path(""));
    assert_eq!(fixture.reviews().await?.len(), 4);

    Ok(())
}

#[laravel::test]
async fn two_reviewers_settle_what_both_answered(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { reviewer, another, .. } = &fixture;
    let score = &fixture.fields.score;

    fixture.open(&app, reviewer).await;
    fixture
        .write(&app, reviewer, score.as_str(), json!(3), 1)
        .await
        .assert_no_content();
    fixture.assessed(&app, another, score.as_str(), json!(8)).await?;

    fixture
        .submit(&app, reviewer)
        .await
        .assert_redirect_to(fixture.path("/assessment"));
    app.get(fixture.path("/assessment"))
        .acting_as(reviewer)
        .await
        .assert_inertia()
        .equals(
            "assessment.conflicts",
            json!([{ "type": "answer", "field": score, "row": null }]),
        );
    fixture
        .write(&app, reviewer, score.as_str(), json!(3), 2)
        .await
        .assert_no_content();
    fixture
        .submit(&app, reviewer)
        .await
        .assert_redirect_to(fixture.path(""));
    assert_eq!(fixture.answer(score, None).await?, Some("3".to_owned()));

    Ok(())
}

#[laravel::test]
async fn a_row_the_owners_remove_goes_whatever_the_reviewers_wrote_in_it(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { reviewer, another, .. } = &fixture;
    let Fields { children, remark, .. } = &fixture.fields;
    let in_row = format!("{remark}:{}", fixture.byron);

    // The owner has yet to see main as the review left it.
    let correction =
        ApplicationChangeset::open(&fixture.application, ChangesetKind::OwnerCorrection, &fixture.owner).await?;
    fixture.assessed(&app, another, &in_row, json!("A poet")).await?;
    fixture.open(&app, reviewer).await;
    fixture
        .write(&app, reviewer, &in_row, json!("A lord"), 2)
        .await
        .assert_no_content();
    assert!(correction.is_open());
    let merge = fixture.delete_row_as_owner(&fixture.byron, 1).await?;
    assert_eq!(merge, models::Merge::Merged);
    assert_eq!(
        fixture.main().await?.rows(children),
        std::slice::from_ref(&fixture.annabella)
    );

    // What the reviewer had yet to submit in it can only be given up.
    app.get(fixture.path("/assessment"))
        .acting_as(reviewer)
        .await
        .assert_inertia()
        .equals("assessment.conflicts.0.type", "row_deleted")
        .equals(&format!("assessment.conflicts.0.values.{remark}.value"), "A lord");
    fixture
        .submit(&app, reviewer)
        .await
        .assert_redirect_to(fixture.path("/assessment"));
    app.put(fixture.path(&format!("/assessment/rows/{}", fixture.byron)))
        .acting_as(reviewer)
        .header("accept", "application/json")
        .json(json!({ "deleted": false, "sequence": 3 }))
        .await
        .assert_status(410);
    app.delete(fixture.path(&format!("/assessment/rows/{}", fixture.byron)))
        .acting_as(reviewer)
        .header("accept", "application/json")
        .await
        .assert_no_content();
    app.get(fixture.path("/assessment"))
        .acting_as(reviewer)
        .await
        .assert_inertia()
        .has_count("assessment.conflicts", 0);

    Ok(())
}

#[laravel::test]
async fn an_application_is_decided_on_once_the_reviewers_have_answered(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let reviewer = fixture.reviewer.clone();
    let score = fixture.fields.score.clone();

    // A review is left open by the start of the review of the application.
    fixture.open(&app, &reviewer).await;
    fixture
        .write(&app, &reviewer, score.as_str(), json!(7), 1)
        .await
        .assert_no_content();
    fixture.application.start_review(&reviewer, &browser()).await?;
    assert_eq!(fixture.reviews().await?.len(), 1);

    // What isn't submitted doesn't count.
    let refused = app
        .post(fixture.path("/decision"))
        .acting_as(&reviewer)
        .from(&fixture.path(""))
        .json(json!({ "decision": "approved" }))
        .await;
    refused.assert_redirect_to(fixture.path(""));
    app.get(fixture.path(""))
        .acting_as(&reviewer)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::DecisionLacksAnswers)
        .equals("application.state", "under_review");
    assert!(
        fixture
            .application
            .decide(Decision::Approved, None, &reviewer, &browser())
            .await
            .is_err()
    );

    fixture
        .submit(&app, &reviewer)
        .await
        .assert_redirect_to(fixture.path(""));
    app.post(fixture.path("/decision"))
        .acting_as(&reviewer)
        .from(&fixture.path(""))
        .json(json!({ "decision": "approved" }))
        .await
        .assert_redirect_to(fixture.path(""));
    let decided = fixture.application.fresh().await?.expect("the application exists");
    assert_eq!(decided.state, ApplicationState::Approved);

    // A decided application is still answered, on the revision it was decided on.
    fixture
        .repository
        .edit_schema(|schema| schema.add_node(everyone("Later", text()), support::first()))
        .await?;
    fixture.repository.publish(&reviewer, &browser()).await?;
    fixture.assessed(&app, &reviewer, score.as_str(), json!(8)).await?;
    assert_eq!(fixture.answer(&score, None).await?, Some("8".to_owned()));
    let latest = fixture.reviews().await?.pop().expect("a review");
    assert_eq!(latest.repository_revision_id, Some(decided.repository_revision_id));

    Ok(())
}

#[laravel::test]
async fn a_review_is_discarded_by_its_reviewer_or_with_their_place(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { reviewer, another, .. } = &fixture;
    fixture.open(&app, reviewer).await;
    fixture.open(&app, another).await;

    app.delete(fixture.path("/assessment?page=page"))
        .acting_as(another)
        .await
        .assert_redirect_to(fixture.path("?page=page"));
    let left = fixture.reviews().await?;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].author_id, Some(reviewer.id));
    let refused = fixture
        .write(&app, another, fixture.fields.score.as_str(), json!(1), 1)
        .await;
    refused.assert_status(409);
    app.get(fixture.path(""))
        .acting_as(another)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::AssessmentClosedMeanwhile);

    // It is open along with a correction, and goes with it.
    ApplicationChangeset::open(&fixture.application, ChangesetKind::ReviewerCorrection, reviewer).await?;
    let team = fixture.application.team().first_or_fail().await?;
    team.remove_member(fixture.membership.clone()).await?;
    let open = ApplicationChangeset::query()
        .filter(ApplicationChangeset::application_id.eq(fixture.application.id))
        .filter(ApplicationChangeset::sequence.is_null())
        .exists()
        .await?;
    assert!(!open);

    Ok(())
}

#[laravel::test]
async fn only_the_reviewers_answer_the_fields_for_them_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let elsewhere = Repository::factory().published().create().await?;
    let addressed_elsewhere = format!(
        "/repositories/{}/applications/{}/assessment",
        elsewhere.id, fixture.application.id
    );
    let stranger = User::factory().create().await?;
    fixture.open(&app, &fixture.reviewer).await;

    let score = &fixture.fields.score;
    for (user, path) in [
        (&fixture.owner, fixture.path("/assessment")),
        (&stranger, fixture.path("/assessment")),
        // The reviewer, through a repository the application isn't of.
        (&fixture.reviewer, addressed_elsewhere),
    ] {
        let added = json!({ "repetition": fixture.fields.visits, "lid": str::uuid(), "position": "a5", "sequence": 1 });
        for request in [
            app.get(&path),
            app.post(&path),
            app.delete(&path),
            app.post(format!("{path}/merge")),
            app.put(format!("{path}/answers/{score}"))
                .json(json!({ "value": 1, "sequence": 1 })),
            app.delete(format!("{path}/answers/{score}")),
            app.post(format!("{path}/rows")).json(added),
            app.put(format!("{path}/rows/{}", fixture.byron))
                .json(json!({ "deleted": true, "sequence": 1 })),
            app.delete(format!("{path}/rows/{}", fixture.byron)),
            app.get(format!("{path}/fields/{score}/options")),
        ] {
            request.acting_as(user).await.assert_not_found();
        }
    }
    assert_eq!(fixture.reviews().await?.len(), 1);
    app.assert_database_count(
        "application_atoms",
        ApplicationAtom::query()
            .filter(ApplicationAtom::since.is_not_null())
            .count()
            .await?,
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_history_and_the_table_tell_the_reviewers_of_their_answers(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fixture { reviewer, another, .. } = &fixture;
    let score = &fixture.fields.score;
    app.travel(1.minute());
    fixture.assessed(&app, reviewer, score.as_str(), json!(7)).await?;

    app.get(fixture.path(""))
        .acting_as(another)
        .await
        .assert_inertia()
        .has_count("history", 2)
        .equals("history.1.type", "review")
        .equals("history.1.user", &reviewer.email);
    app.get(format!("/applications/{}", fixture.application.id))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .has_count("history", 1);
    for (reader, told) in [(Reader::Applicant, 1), (Reader::Reviewer, 2)] {
        let document = ApplicationDocument::of(&fixture.application, reader).await?;
        let data = serde_json::to_value(&document)?;
        assert_eq!(data["history"].as_array().map(Vec::len), Some(told));
        assert!(document.render().await?.starts_with(b"%PDF-"));
    }

    let mut view = RepositoryView::add(&fixture.repository, another, "Scores").await?;
    let available = ViewColumn::available(&fixture.repository.aggregate_schema().await?);
    let columns = ViewColumns::chosen(&[format!("node:{score}")], &available).expect("the column is there");
    update!(view { columns }).await?;
    app.get(format!(
        "/repositories/{}/applications?view={}",
        fixture.repository.id, view.id
    ))
    .acting_as(another)
    .await
    .assert_inertia()
    .equals(&format!("applications.data.0.values.{score}.value"), 7);

    Ok(())
}
