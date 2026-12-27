use app::models::schema::{Audience, Condition, NodeAttributes, NodeId, NodeKind, Position, Unit};
use app::models::{
    self, Answers, ApplicationAtom, ApplicationChangeset, ApplicationState, AtomData, ChangesetKind, FieldKey,
    Repository, RowId, RowRef, Shown, Team, TeamMembership, User, UserAgent,
};
use laravel::model::create;
use laravel::str;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::support;

use support::{labelled, write_answer};

/// The fields of the form, on the page of `with_form()`, after its required `Name`.
struct Fields {
    name: NodeId,
    member: NodeId,
    /// Shown to members only.
    number: NodeId,
    children: NodeId,
    /// Required, in each row.
    child: NodeId,
}

/// A draft started by its owner, to a published repository with a team.
struct Fixture {
    application: models::Application,
    owner: User,
    repository: Repository,
    team: Team,
    fields: Fields,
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

            let member = schema.add_node(
                field("Already a member", NodeKind::Boolean { required: false }),
                on_page(&name),
            )?;
            let number = schema.add_node(
                NodeAttributes {
                    condition: Condition::parse(&json!(["=", format!("node:{member}"), true])).ok(),
                    ..field("Member number", text(false))
                },
                on_page(&member),
            )?;
            let children = schema.add_node(field("Children", NodeKind::Repetition), on_page(&number))?;
            let child = schema.add_node(
                field("First name", text(true)),
                Position {
                    parent: Some(children.clone()),
                    after: None,
                },
            )?;

            Ok(Fields {
                name,
                member,
                number,
                children,
                child,
            })
        })
        .await?;

    let manager = User::factory().create().await?;
    repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    let application = models::Application::start(&repository, &owner).await?;
    let team = repository.teams().query().first_or_fail().await?;

    Ok(Fixture {
        application,
        owner,
        repository,
        team,
        fields,
    })
}

fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn text(required: bool) -> NodeKind {
    NodeKind::Text {
        required,
        max_length: None,
    }
}

fn show(application: &models::Application) -> String {
    format!("/applications/{}", application.id)
}

fn submission(application: &models::Application) -> String {
    format!("/applications/{}/submission", application.id)
}

/// Submits the application from its page, as its owner would.
async fn submit(app: &Application, fixture: &Fixture) -> TestResponse {
    app.post(submission(&fixture.application))
        .acting_as(&fixture.owner)
        .from(&show(&fixture.application))
        .header("user-agent", "Firefox")
        .await
}

async fn write(fixture: &Fixture, field: &NodeId, value: Value) -> laravel::Result<()> {
    write_answer(&fixture.application, &fixture.owner, field, value).await
}

/// Adds a row to the repetition of the draft, with its field answered.
async fn add_child(fixture: &Fixture, name: &str) -> laravel::Result<RowId> {
    let draft = ApplicationChangeset::draft_of(&fixture.application).await?;
    let row = draft
        .add_row(
            &fixture.owner,
            &fixture.fields.children,
            str::uuid(),
            "a0".to_owned(),
            0,
        )
        .await?;
    let key = FieldKey {
        node: fixture.fields.child.clone(),
        row: Some(RowRef::Id(row.clone())),
    };

    draft.write_answer(&fixture.owner, &key, Some(json!(name)), 0).await?;

    Ok(row)
}

async fn draft(fixture: &Fixture) -> laravel::Result<ApplicationChangeset> {
    ApplicationChangeset::query()
        .filter(ApplicationChangeset::application_id.eq(fixture.application.id))
        .filter(ApplicationChangeset::kind.eq(ChangesetKind::Draft))
        .first_or_fail()
        .await
}

#[laravel::test]
async fn a_draft_is_refused_once_for_each_field_it_lacks(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields { name, child, .. } = &fixture.fields;

    for _ in 0..3 {
        let draft = ApplicationChangeset::draft_of(&fixture.application).await?;
        draft
            .add_row(
                &fixture.owner,
                &fixture.fields.children,
                str::uuid(),
                "a0".to_owned(),
                0,
            )
            .await?;
    }

    // Left blank in its 3 rows, the name of a child is refused once.
    submit(&app, &fixture)
        .await
        .assert_redirect_back_with_errors(&[name.as_str(), child.as_str()])
        .assert_invalid_messages(&[
            (name.as_str(), "This field has to be answered."),
            (child.as_str(), "This field has to be answered."),
        ]);
    app.post(submission(&fixture.application))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_count_at(&format!("errors.{child}"), 1);

    let application = fixture.application.fresh().await?.expect("the application");
    assert_eq!(application.state, ApplicationState::Draft);
    assert!(draft(&fixture).await?.is_open());

    Ok(())
}

#[laravel::test]
async fn submissions_are_throttled(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    // Each is refused, as the draft lacks its name.
    for _ in 0..20 {
        submit(&app, &fixture).await.assert_redirect();
    }

    submit(&app, &fixture).await.assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn an_answer_beyond_what_its_field_allows_is_refused_with_the_bound_it_breaks(
    app: Application,
) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let after = fixture.fields.children.clone();
    let kinds = [
        ("Consents", NodeKind::Boolean { required: true }),
        (
            "Distance",
            NodeKind::Integer {
                required: false,
                positive: false,
                min: Some(10),
                max: None,
                unit: Some(Unit::Kilometre),
            },
        ),
        (
            "Height",
            NodeKind::Float {
                required: false,
                positive: false,
                min: None,
                max: Some(2.5),
                unit: None,
            },
        ),
        (
            "Savings",
            NodeKind::Integer {
                required: false,
                positive: true,
                min: None,
                max: None,
                unit: None,
            },
        ),
        (
            "Start",
            NodeKind::Date {
                required: false,
                past: false,
                min: Some(date(2024, 5, 10)),
                max: None,
            },
        ),
        (
            "End",
            NodeKind::DateTime {
                required: false,
                past: false,
                min: None,
                max: Some(date(2024, 12, 1).at(9, 5, 0, 0)),
            },
        ),
        (
            "Born",
            NodeKind::Date {
                required: false,
                past: true,
                min: None,
                max: None,
            },
        ),
        (
            "Arrived",
            NodeKind::DateTime {
                required: false,
                past: true,
                min: None,
                max: None,
            },
        ),
        (
            "Motto",
            NodeKind::Text {
                required: false,
                max_length: Some(20),
            },
        ),
    ];
    let ids = fixture
        .repository
        .edit_schema(|schema| {
            let mut last = after;
            let mut ids = Vec::new();

            for (label, kind) in kinds {
                let at = Position {
                    parent: Some(support::page()),
                    after: Some(last),
                };
                last = schema.add_node(field(label, kind), at)?;
                ids.push(last.clone());
            }

            Ok(ids)
        })
        .await?;
    let manager = User::factory().create().await?;
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    let [consents, distance, height, savings, start, end, born, arrived, motto] = &ids[..] else {
        unreachable!("a field of each kind");
    };
    write(&fixture, &fixture.fields.name, json!("Ada")).await?;
    for (field, value) in [
        (distance, json!(5)),
        (height, json!(3)),
        (savings, json!(-1)),
        (start, json!("2024-05-01")),
        (end, json!("2024-12-02T10:00")),
        (born, json!("2999-01-01")),
        (arrived, json!("2999-01-01T12:00")),
        (motto, json!("Per ardua ad astra")),
    ] {
        write(&fixture, field, value).await?;
    }

    // The form asks for less of the motto once it was written.
    fixture
        .repository
        .edit_schema_against_published(|schema, published| {
            let shorter = NodeKind::Text {
                required: false,
                max_length: Some(5),
            };

            schema.update_node(motto, field("Motto", shorter), published)
        })
        .await?;
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    submit(&app, &fixture).await.assert_invalid_messages(&[
        (consents.as_str(), "This has to be switched on."),
        (distance.as_str(), "The answer can't be less than 10\u{a0}km."),
        (height.as_str(), "The answer can't be more than 2.5."),
        (savings.as_str(), "The answer can't be negative."),
        (start.as_str(), "The date can't be before 10 May 2024."),
        (end.as_str(), "The date can't be after 1 Dec 2024, 09:05."),
        (born.as_str(), "The date can't be after today."),
        (arrived.as_str(), "The date and time can't be in the future."),
        (motto.as_str(), "The answer can be 5 characters long."),
    ]);

    let application = fixture.application.fresh().await?.expect("the application");
    assert_eq!(application.state, ApplicationState::Draft);

    Ok(())
}

#[laravel::test]
async fn a_submitted_draft_is_merged_as_the_first_sequence(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        name,
        member,
        number,
        children,
        child,
    } = &fixture.fields;

    write(&fixture, name, json!("Ada")).await?;
    let byron = add_child(&fixture, "Byron").await?;

    submit(&app, &fixture)
        .await
        .assert_redirect_to(submission(&fixture.application));

    let application = fixture.application.fresh().await?.expect("the application");
    let merged = draft(&fixture).await?;
    assert_eq!(application.state, ApplicationState::Submitted);
    assert_eq!(merged.sequence, Some(1));
    assert_eq!(merged.author_id, Some(fixture.owner.id));
    assert_eq!(merged.repository_revision_id, Some(application.repository_revision_id));
    assert_eq!(merged.merged_at, application.submitted_at);
    assert_eq!(merged.user_agent.as_deref(), Some("Firefox"));

    let atoms = ApplicationAtom::query()
        .filter(ApplicationAtom::changeset_id.eq(merged.id))
        .get()
        .await?;
    assert_eq!(atoms.len(), 3);
    assert!(atoms.iter().all(|atom| atom.since == Some(1) && atom.until.is_none()));
    // A lid is for the retries of a request, not for the record.
    assert!(atoms.iter().all(|atom| atom.lid.is_none()));

    let schema = application.schema().await?;
    let main = Answers::main(&application).await?.on(&schema);
    assert_eq!(main.sequence(), 1);
    assert_eq!(main.value(name, None), Some(&Shown::Text("Ada".to_owned())));
    assert_eq!(main.rows(children), std::slice::from_ref(&byron));
    assert_eq!(main.value(child, Some(&byron)), Some(&Shown::Text("Byron".to_owned())));
    assert_eq!(main.value(member, None), Some(&Shown::Boolean(false)));
    assert_eq!(main.value(number, None), None);

    Ok(())
}

#[laravel::test]
async fn what_the_draft_hides_or_deleted_is_not_merged(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        name,
        member,
        number,
        children,
        ..
    } = &fixture.fields;

    write(&fixture, name, json!("Ada")).await?;
    write(&fixture, member, json!(true)).await?;
    write(&fixture, number, json!("A-12")).await?;
    // No longer a member, the applicant isn't asked for their number.
    write(&fixture, member, json!(false)).await?;
    let byron = add_child(&fixture, "Byron").await?;
    let thrown_away = add_child(&fixture, "Cy").await?;
    ApplicationChangeset::draft_of(&fixture.application)
        .await?
        .change_row(&fixture.owner, &RowRef::Id(thrown_away.clone()), None, Some(true), 0)
        .await?;

    submit(&app, &fixture).await.assert_redirect();

    let merged = ApplicationAtom::query()
        .filter(ApplicationAtom::changeset_id.eq(draft(&fixture).await?.id))
        .get()
        .await?;
    // The switch that was turned off says what no atom says, and isn't kept.
    assert!(
        merged
            .iter()
            .all(|atom| atom.node_id != *number && atom.node_id != *member)
    );
    // Nor the row that was deleted, with what was written in it.
    assert!(merged.iter().all(|atom| atom.row_id.as_ref() != Some(&thrown_away)));
    assert!(merged.iter().any(|atom| atom.row_id.as_ref() == Some(&byron)
        && atom.node_id == *children
        && matches!(atom.data, AtomData::Row(_))));

    Ok(())
}

#[laravel::test]
async fn a_draft_left_empty_is_merged_all_the_same(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    // A form of a page that asks nothing.
    let repository = Repository::factory().published().with_reviewers().create().await?;
    let application = models::Application::start(&repository, &owner).await?;

    app.post(submission(&application))
        .acting_as(&owner)
        .await
        .assert_redirect_to(submission(&application));

    let merged = ApplicationChangeset::query()
        .filter(ApplicationChangeset::application_id.eq(application.id))
        .first_or_fail()
        .await?;
    assert_eq!(merged.sequence, Some(1));

    Ok(())
}

#[laravel::test]
async fn a_submission_answers_to_the_revision_the_application_is_on_by_then(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    write(&fixture, &fixture.fields.name, json!("Ada")).await?;
    add_child(&fixture, "Byron").await?;

    // Published after the page was read, which moves the application to the revision.
    let email = fixture
        .repository
        .edit_schema(|schema| schema.add_node(field("Email", text(true)), support::first()))
        .await?;
    let manager = User::factory().create().await?;
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    submit(&app, &fixture)
        .await
        .assert_redirect_back_with_errors(&[email.as_str()]);

    Ok(())
}

#[laravel::test]
async fn the_owners_are_thanked_once_the_application_is_submitted(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let stranger = User::factory().create().await?;

    // A draft is still to be filled in.
    app.get(submission(&fixture.application))
        .acting_as(&fixture.owner)
        .await
        .assert_redirect_to(show(&fixture.application));

    write(&fixture, &fixture.fields.name, json!("Ada")).await?;
    submit(&app, &fixture).await.assert_redirect();

    for _ in 0..2 {
        app.get(submission(&fixture.application))
            .acting_as(&fixture.owner)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Applications/Submission")
            .equals("application.id", fixture.application.id.to_string())
            .missing_flash("notice");
    }

    app.get(submission(&fixture.application))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

fn reviewed(fixture: &Fixture) -> String {
    format!(
        "/repositories/{}/applications/{}",
        fixture.repository.id, fixture.application.id
    )
}

fn as_submitted(fixture: &Fixture) -> String {
    format!("{}/as-submitted", reviewed(fixture))
}

/// A member of the team the application is submitted to.
async fn reviewer(fixture: &Fixture) -> laravel::Result<User> {
    let reviewer = User::factory().create().await?;
    create!(TeamMembership {
        team: &fixture.team,
        user: &reviewer
    })
    .await?;

    Ok(reviewer)
}

#[laravel::test]
async fn reviewers_see_the_application_as_submitted_once_its_form_changed(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let reviewer = reviewer(&fixture).await?;
    let name = fixture.fields.name.clone();
    write(&fixture, &name, json!("Ada")).await?;
    submit(&app, &fixture).await.assert_redirect();

    app.get(reviewed(&fixture))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("application.changed_since_submitted", false);

    let email = fixture
        .repository
        .edit_schema(|schema| schema.add_node(field("Email", text(false)), support::first()))
        .await?;
    let manager = User::factory().create().await?;
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    app.get(reviewed(&fixture))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("application.changed_since_submitted", true);

    let never_names_the_email = |nodes: Value| !nodes.to_string().contains(email.as_str());
    app.get(as_submitted(&fixture))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/ApplicationAsSubmitted")
        .equals("application.submitted_by", fixture.owner.email.as_str())
        .satisfies("form.nodes", never_names_the_email)
        .equals("form.answers.sequence", 1)
        .equals(&format!("form.answers.values.{name}.value"), "Ada");

    Ok(())
}

#[laravel::test]
async fn reviewers_see_the_application_as_submitted_once_it_was_corrected(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = reviewer(&fixture).await?;
    let name = &fixture.fields.name;
    write(&fixture, name, json!("Ada")).await?;
    submit(&app, &fixture).await.assert_redirect();
    correct(&fixture, name, "Ada Lovelace").await?;

    let shown = format!("form.answers.values.{name}.value");
    app.get(show(&fixture.application))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals(&shown, "Ada Lovelace");
    app.get(reviewed(&fixture))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("application.changed_since_submitted", true)
        .equals(&shown, "Ada Lovelace");
    app.get(as_submitted(&fixture))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals(&shown, "Ada");

    Ok(())
}

/// Corrects an answer of the submitted application, as its owner does.
async fn correct(fixture: &Fixture, field: &NodeId, value: &str) -> laravel::Result<()> {
    let application = fixture.application.fresh().await?.expect("the application exists");
    let kind = ChangesetKind::OwnerCorrection;
    let key = FieldKey {
        node: field.clone(),
        row: None,
    };

    ApplicationChangeset::open(&application, kind, &fixture.owner)
        .await?
        .write_answer(&fixture.owner, &key, Some(json!(value)), 1)
        .await?;
    ApplicationChangeset::merge(&application, kind, &fixture.owner, &UserAgent::new("Firefox")).await?;

    Ok(())
}

#[laravel::test]
async fn only_reviewers_see_the_application_as_submitted(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let reviewer = reviewer(&fixture).await?;
    write(&fixture, &fixture.fields.name, json!("Ada")).await?;

    // Not before it is submitted.
    app.get(as_submitted(&fixture))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    submit(&app, &fixture).await.assert_redirect();

    for user in [&fixture.owner, &User::factory().create().await?] {
        app.get(as_submitted(&fixture)).acting_as(user).await.assert_not_found();
    }

    // Nor through another repository.
    let other = Repository::factory().published().create().await?;
    app.get(format!(
        "/repositories/{}/applications/{}/as-submitted",
        other.id, fixture.application.id
    ))
    .acting_as(&reviewer)
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_answer_to_a_field_since_kept_to_the_reviewers_is_not_submitted(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let mut repository = Repository::factory().with_reviewers().with_form().create().await?;
    let risk = |audience, required| NodeAttributes {
        label: "Risk level".to_owned(),
        description: None,
        audience,
        read_only: false,
        condition: None,
        kind: NodeKind::Text {
            required,
            max_length: None,
        },
    };
    let browser = UserAgent::new("Firefox");
    let (name, field) = repository
        .edit_schema(|schema| {
            let name = support::labelled(schema, "Name");
            let place = Position {
                parent: Some(support::page()),
                after: Some(name.clone()),
            };

            Ok((name, schema.add_node(risk(Audience::Everyone, false), place)?))
        })
        .await?;
    repository.publish(&owner, &browser).await?;

    let application = models::Application::start(&repository, &owner).await?;
    let draft = ApplicationChangeset::draft_of(&application).await?;
    for (node, value) in [(&name, "Ada"), (&field, "None at all")] {
        let key = FieldKey {
            node: node.clone(),
            row: None,
        };
        draft.write_answer(&owner, &key, Some(json!(value)), 0).await?;
    }

    repository
        .edit_schema(|schema| {
            schema
                .update_node(&field, risk(Audience::Reviewers, true), None)
                .map(|_| ())
        })
        .await?;
    repository.publish(&owner, &browser).await?;
    let mut application = application.fresh().await?.expect("the application exists");
    application.submit(&owner, &browser).await?;

    let answers = Answers::main(&application).await?.on(&application.schema().await?);
    assert_eq!(answers.value(&field, None), None);
    assert!(application.lacks_review().await?);

    Ok(())
}
