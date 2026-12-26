use app::http::handlers::repositories;
use app::models::schema::{Audience, Children, Condition, NodeAttributes, NodeId, NodeKind, Position, Unit};
use app::models::{
    Application as Submission, ApplicationChangeset, Decision, FieldKey, Repository, RepositoryView, RowId, RowRef,
    Team, User, UserAgent, ViewColumn, ViewColumns,
};
use laravel::model::{create, update};
use laravel::str;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

use support::{labelled, write_answer};

/// A repository whose default team has the reviewer in it.
pub async fn reviewed_repository() -> laravel::Result<(Repository, User)> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;

    repository.assign(&team).await?;
    repository.make_default(&team).await?;

    Ok((repository, reviewer))
}

pub async fn publish(repository: &mut Repository) -> laravel::Result<()> {
    let manager = User::factory().create().await?;

    repository.publish(&manager, &browser()).await
}

pub fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

pub fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

pub fn text() -> NodeKind {
    NodeKind::Text {
        required: false,
        max_length: None,
    }
}

pub fn shown_if(rule: Value) -> Option<Condition> {
    Some(Condition::parse(&rule).expect("the rule is written right"))
}

pub fn source(node: &NodeId) -> String {
    format!("node:{node}")
}

pub fn inside(parent: &NodeId, after: Option<&NodeId>) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: after.cloned(),
    }
}

/// Adds a row to the repetition in the draft, with the fields answered in it.
pub async fn add_row(
    application: &Submission,
    owner: &User,
    repetition: &NodeId,
    position: &str,
    answers: &[(&NodeId, Value)],
) -> laravel::Result<RowId> {
    let draft = ApplicationChangeset::draft_of(application).await?;
    let row = draft
        .add_row(owner, repetition, str::uuid(), position.to_owned(), 0)
        .await?;

    for (field, value) in answers {
        let key = FieldKey {
            node: (*field).clone(),
            row: Some(RowRef::Id(row.clone())),
        };

        draft.write_answer(owner, &key, Some(value.clone()), 0).await?;
    }

    Ok(row)
}

/// The reviewer's view of the repository that shows the columns of the nodes.
async fn view_of(repository: &Repository, reviewer: &User, nodes: &[&NodeId]) -> laravel::Result<RepositoryView> {
    let mut view = RepositoryView::add(repository, reviewer, "Answers").await?;
    let names: Vec<_> = nodes.iter().map(|node| format!("node:{node}")).collect();
    let available = ViewColumn::available(&repository.aggregate_schema().await?);

    let columns = ViewColumns::chosen(&names, &available).expect("the table has the columns");

    update!(view { columns }).await?;

    Ok(view)
}

fn shown(view: &RepositoryView) -> String {
    format!("/repositories/{}/applications?view={}", view.repository_id, view.id)
}

fn text_value(value: &str) -> Value {
    json!({ "type": "text", "value": value })
}

#[laravel::test]
async fn the_table_shows_what_the_applications_answer(app: Application) -> laravel::Result<()> {
    let (mut repository, reviewer) = reviewed_repository().await?;
    let schema = repository.draft_revision().first_or_fail().await?.schema;
    let name = labelled(&schema, "Name");

    let (member, number, children, first_name, allergic, allergy, notes) = repository
        .edit_schema(|schema| {
            let member = schema.add_node(
                field("Member", NodeKind::Boolean { required: false }),
                inside(&support::page(), Some(&name)),
            )?;
            let number = schema.add_node(
                NodeAttributes {
                    condition: shown_if(json!(["=", source(&member), true])),
                    ..field("Member number", text())
                },
                inside(&support::page(), Some(&member)),
            )?;
            let children = schema.add_node(
                field("Children", NodeKind::Repetition),
                inside(&support::page(), Some(&number)),
            )?;
            let first_name = schema.add_node(field("First name", text()), inside(&children, None))?;
            let allergic = schema.add_node(
                field("Allergic", NodeKind::Boolean { required: false }),
                inside(&children, Some(&first_name)),
            )?;
            let allergy = schema.add_node(
                NodeAttributes {
                    condition: shown_if(json!(["=", source(&allergic), true])),
                    ..field("Allergy", text())
                },
                inside(&children, Some(&allergic)),
            )?;
            let notes = schema.add_node(field("Notes", text()), inside(&support::page(), Some(&children)))?;

            Ok((member, number, children, first_name, allergic, allergy, notes))
        })
        .await?;
    publish(&mut repository).await?;

    let ada = User::factory().create().await?;
    let mut first = Submission::start(&repository, &ada).await?;
    write_answer(&first, &ada, &name, json!("Ada")).await?;
    write_answer(&first, &ada, &member, json!(true)).await?;
    write_answer(&first, &ada, &number, json!("42")).await?;
    write_answer(&first, &ada, &notes, json!("Nothing to add")).await?;
    // Placed ahead of the first one added.
    let bob = add_row(
        &first,
        &ada,
        &children,
        "a1",
        &[
            (&first_name, json!("Bob")),
            (&allergic, json!(true)),
            (&allergy, json!("Nuts")),
        ],
    )
    .await?;
    let alice = add_row(&first, &ada, &children, "a0", &[(&first_name, json!("Alice"))]).await?;
    first.submit(&ada, &browser()).await?;

    app.travel(1.hour());

    let grace = User::factory().create().await?;
    let mut second = Submission::start(&repository, &grace).await?;
    write_answer(&second, &grace, &name, json!("Grace")).await?;
    second.submit(&grace, &browser()).await?;

    let view = view_of(
        &repository,
        &reviewer,
        &[&name, &member, &number, &first_name, &allergy],
    )
    .await?;

    app.get(shown(&view))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view.columns.1", format!("node:{name}"))
        // An application's line holds the fields outside any repetition.
        .equals("applications.data.1.id", first.id)
        .equals(
            "applications.data.1.values",
            json!({
                name.to_string(): text_value("Ada"),
                member.to_string(): { "type": "boolean", "value": true },
                number.to_string(): text_value("42"),
            }),
        )
        // Under it, a line for each row, in their order, with the fields of the repetition. A
        // field its condition hides in a row is left out of the row's.
        .equals(
            "applications.data.1.rows",
            json!([
                {
                    "repetition": children,
                    "id": alice,
                    "values": { first_name.to_string(): text_value("Alice") },
                },
                {
                    "repetition": children,
                    "id": bob,
                    "values": {
                        first_name.to_string(): text_value("Bob"),
                        allergy.to_string(): text_value("Nuts"),
                    },
                },
            ]),
        )
        // A switch left off is off, and what it hides is left out. No row, no line.
        .equals("applications.data.0.id", second.id)
        .equals(
            "applications.data.0.values",
            json!({
                name.to_string(): text_value("Grace"),
                member.to_string(): { "type": "boolean", "value": false },
            }),
        )
        .equals("applications.data.0.rows", json!([]));

    // A repetition's own column counts its rows, and the rows have lines only for a column in
    // them.
    let counted = view_of(&repository, &reviewer, &[&children]).await?;

    app.get(shown(&counted))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals(
            "applications.data.1.values",
            json!({ children.to_string(): { "type": "integer", "value": 2 } }),
        )
        .equals("applications.data.1.rows", json!([]));

    // A view of no node shows no answer.
    let unanswered = view_of(&repository, &reviewer, &[]).await?;

    app.get(shown(&unanswered))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("applications.data.1.values", json!({}))
        .equals("applications.data.1.rows", json!([]));

    Ok(())
}

#[laravel::test]
async fn a_decided_application_is_shown_as_the_latest_form_has_it(app: Application) -> laravel::Result<()> {
    let (mut repository, reviewer) = reviewed_repository().await?;
    let schema = repository.draft_revision().first_or_fail().await?.schema;
    let name = labelled(&schema, "Name");
    let distance = |unit| {
        field(
            "Distance",
            NodeKind::Integer {
                required: false,
                positive: false,
                min: None,
                max: None,
                unit: Some(unit),
            },
        )
    };

    let (length, nickname, comment) = repository
        .edit_schema(|schema| {
            let length = schema.add_node(distance(Unit::Kilometre), inside(&support::page(), Some(&name)))?;
            let nickname = schema.add_node(field("Nickname", text()), inside(&support::page(), Some(&length)))?;
            let comment = schema.add_node(field("Comment", text()), inside(&support::page(), Some(&nickname)))?;

            Ok((length, nickname, comment))
        })
        .await?;
    publish(&mut repository).await?;

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    write_answer(&application, &applicant, &name, json!("Ada")).await?;
    write_answer(&application, &applicant, &length, json!(5)).await?;
    write_answer(&application, &applicant, &nickname, json!("Ady")).await?;
    write_answer(&application, &applicant, &comment, json!("Thanks")).await?;
    application.submit(&applicant, &browser()).await?;
    application.start_review(&reviewer, &browser()).await?;
    application
        .decide(Decision::Approved, None, &reviewer, &browser())
        .await?;

    repository
        .edit_schema_against_published(|schema, published| {
            schema.update_node(&length, distance(Unit::Metre), published)?;
            schema.remove_node(&nickname, Children::Restrict)?;
            schema.update_node(
                &comment,
                NodeAttributes {
                    condition: shown_if(json!(["blank?", source(&name)])),
                    ..field("Comment", text())
                },
                published,
            )?;

            Ok(())
        })
        .await?;
    publish(&mut repository).await?;

    let view = view_of(&repository, &reviewer, &[&length, &nickname, &comment]).await?;

    // In the latest unit, with what the latest form no longer asks, and hidden by its latest
    // conditions.
    app.get(shown(&view))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("applications.data.0.id", application.id)
        .equals(
            "applications.data.0.values",
            json!({
                length.to_string(): { "type": "integer", "value": 5000 },
                nickname.to_string(): text_value("Ady"),
            }),
        );

    Ok(())
}

#[laravel::test]
async fn the_table_is_shown_a_page_at_a_time(app: Application) -> laravel::Result<()> {
    let (mut repository, reviewer) = reviewed_repository().await?;
    publish(&mut repository).await?;

    let applicant = User::factory().create().await?;

    for _ in 0..51 {
        let mut application = Submission::start(&repository, &applicant).await?;

        support::answer_name(&application, &applicant).await?;
        application.submit(&applicant, &browser()).await?;
        app.travel(1.minute());
    }

    let view = view_of(&repository, &reviewer, &[]).await?;

    app.get(shown(&view))
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .has_count("applications.data", 50)
        .equals("applications.total", 51)
        // The next page is of the same view.
        .equals(
            "applications.next_page_url",
            format!(
                "{}?view={}&page=2",
                route!(repositories::applications::index, repository.id)?,
                view.id
            ),
        );

    app.get(format!("{}&page=2", shown(&view)))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view.id", view.id)
        .has_count("applications.data", 1);

    Ok(())
}
