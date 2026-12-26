use app::models::schema::{Audience, Children, NodeAttributes, NodeKind, Position, SchemaError};
use app::models::{Organization, Repository, RepositoryRevision, Schema, Team, User, UserAgent};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use crate::support;

/// An organization and one of its members, who gets to manage its repositories.
async fn organization_and_manager() -> laravel::Result<(Organization, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((organization, manager))
}

async fn fresh(repository: &Repository) -> laravel::Result<Repository> {
    Ok(repository.fresh().await?.expect("the repository exists"))
}

/// Publishes the repository, as one who manages it would from their browser.
async fn publish(repository: &mut Repository) -> laravel::Result<()> {
    let manager = User::factory().create().await?;

    repository.publish(&manager, &UserAgent::new("Firefox")).await
}

/// Where the organization's members manage the repository.
fn manage(repository: &Repository) -> String {
    format!("/repositories/{}", repository.id)
}

fn labelled(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn text(label: &str) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Text {
            required: false,
            max_length: None,
        },
    )
}

/// The labels of the nodes on the page of the schema, in order.
fn labels(schema: &Schema) -> Vec<&str> {
    support::on_page(schema)
        .iter()
        .map(|node| node.attributes.label.as_str())
        .collect()
}

fn publication(repository: &Repository) -> String {
    format!("{}/publication", manage(repository))
}

/// The publication, sent as the page that confirms it does: with the version it showed.
async fn confirmed(repository: &Repository) -> laravel::Result<String> {
    let version = fresh(repository).await?.publication().await?.version;

    Ok(format!("{}?version={version}", publication(repository)))
}

fn closure(repository: &Repository) -> String {
    format!("{}/closure", manage(repository))
}

#[laravel::test]
async fn a_repository_is_born_with_a_draft_revision(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;

    app.post(format!("/organizations/{}/repositories", organization.id))
        .acting_as(&manager)
        .form([("name", "engine"), ("path", "engine")])
        .await
        .assert_redirect();

    let repository = Repository::first_where(Repository::name.eq("engine"))
        .await?
        .expect("the repository is created");
    let revisions = repository.revisions().get().await?;

    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0].published_at, None);
    assert_eq!(revisions[0].schema, Schema::default());
    assert_eq!(repository.draft_revision().first_or_fail().await?.id, revisions[0].id);
    assert!(repository.published_revision().first().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn publishing_a_repository_publishes_its_draft_revision(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_form() { organization: &organization }).await?;
    let first = repository.draft_revision().first_or_fail().await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    let repository = fresh(&repository).await?;
    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("publishing gives the repository a published revision");
    let draft = repository.draft_revision().first_or_fail().await?;

    assert_eq!(published.id, first.id);
    assert!(repository.published_at.is_some());
    assert_eq!(published.published_at, repository.published_at);
    assert_ne!(draft.id, first.id);
    assert_eq!(draft.published_at, None);
    assert_eq!(repository.revisions().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn the_next_draft_starts_from_the_schema_that_was_published(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;
    let mut first = repository.draft_revision().first_or_fail().await?;

    let mut schema = support::blank();
    let identity = schema
        .add_node(labelled("Identity", NodeKind::Section), support::first())
        .expect("a section is added");
    let name = NodeKind::Text {
        required: true,
        max_length: Some(80),
    };
    schema
        .add_node(
            labelled("Name", name),
            Position {
                parent: Some(identity),
                after: None,
            },
        )
        .expect("a text is added");

    update!(first { schema: schema.clone() }).await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("publishing gives the repository a published revision");
    let draft = repository.draft_revision().first_or_fail().await?;

    assert_eq!(published.id, first.id);
    assert_eq!(published.schema, schema);
    assert_eq!(draft.schema, schema);

    Ok(())
}

#[laravel::test]
async fn a_change_to_the_schema_is_made_to_the_draft_revision(_app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().with_page().create().await?;

    let name = repository
        .edit_schema(|schema| schema.add_node(text("Name"), support::first()))
        .await?;
    repository
        .edit_schema_against_published(|schema, published| schema.update_node(&name, text("Full name"), published))
        .await?;

    let draft = repository.draft_revision().first_or_fail().await?;

    assert_eq!(labels(&draft.schema), ["Full name"]);
    assert_eq!(draft.schema.nodes()[0].children[0].id, name);

    Ok(())
}

#[laravel::test]
async fn a_change_the_schema_refuses_is_not_made(_app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().with_page().create().await?;

    let name = repository
        .edit_schema(|schema| schema.add_node(text("Name"), support::first()))
        .await?;
    let before = repository.draft_revision().first_or_fail().await?.schema;

    let blank = repository
        .edit_schema(|schema| schema.add_node(text(" "), support::first()))
        .await
        .expect_err("a node needs a label");
    let misplaced = repository
        .edit_schema(|schema| {
            let inside = Position {
                parent: Some(name.clone()),
                after: None,
            };

            schema.add_node(text("Age"), inside)
        })
        .await
        .expect_err("a text holds no node");
    let half_done = repository
        .edit_schema(|schema| {
            schema.add_node(text("Age"), support::first())?;
            schema.remove_node(&name, Children::Restrict)?;
            schema.remove_node(&name, Children::Restrict)
        })
        .await
        .expect_err("the node is removed once");

    assert_eq!(blank.downcast_ref(), Some(&SchemaError::BlankLabel));
    assert_eq!(blank.status().as_u16(), 422);
    assert_eq!(misplaced.downcast_ref(), Some(&SchemaError::NotAContainer));
    assert_eq!(misplaced.status().as_u16(), 409);
    assert_eq!(half_done.status().as_u16(), 404);
    assert_eq!(repository.draft_revision().first_or_fail().await?.schema, before);

    Ok(())
}

#[laravel::test]
async fn a_change_to_the_schema_answers_to_the_published_one_and_leaves_it_alone(
    _app: Application,
) -> laravel::Result<()> {
    let mut repository = Repository::factory().with_page().with_reviewers().create().await?;
    let integer = NodeKind::Integer {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit: None,
    };

    let age = repository
        .edit_schema(|schema| schema.add_node(text("Age"), support::first()))
        .await?;
    repository
        .edit_schema_against_published(|schema, published| {
            schema.update_node(&age, labelled("Age", integer.clone()), published)
        })
        .await?;

    publish(&mut repository).await?;

    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("publishing gives the repository a published revision");
    let date = NodeKind::Date {
        required: false,
        past: false,
        min: None,
        max: None,
    };

    let retyped = repository
        .edit_schema_against_published(|schema, published| schema.update_node(&age, labelled("Age", date), published))
        .await
        .expect_err("the node was published as an integer");
    repository
        .edit_schema(|schema| schema.add_node(labelled("Height", integer), support::first()))
        .await?;

    let draft = repository.draft_revision().first_or_fail().await?;

    assert_eq!(retyped.downcast_ref(), Some(&SchemaError::RetypeNotAllowed));
    assert_eq!(labels(&draft.schema), ["Height", "Age"]);
    assert_eq!(
        published.fresh().await?.expect("the revision exists").schema,
        published.schema
    );
    assert_eq!(labels(&published.schema), ["Age"]);

    Ok(())
}

#[laravel::test]
async fn a_repository_reopened_as_it_was_keeps_its_revisions(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let first = repository
        .published_revision()
        .first()
        .await?
        .expect("a published repository has a published revision");
    let second = repository.draft_revision().first_or_fail().await?;

    app.travel(1.day());

    app.post(closure(&repository))
        .acting_as(&manager)
        .await
        .assert_redirect();

    app.travel(1.day());

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    let repository = fresh(&repository).await?;
    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("the repository keeps a published revision");

    // The form has nothing new to publish: the reopening dates the repository, not a revision.
    assert_eq!(published.id, first.id);
    assert_eq!(published.published_at, first.published_at);
    assert!(repository.published_at > first.published_at);
    assert_eq!(repository.revisions().count().await?, 2);
    assert_eq!(repository.draft_revision().first_or_fail().await?.id, second.id);

    Ok(())
}

#[laravel::test]
async fn reopening_a_repository_publishes_the_changes_to_its_form(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let first = repository
        .published_revision()
        .first()
        .await?
        .expect("a published repository has a published revision");
    let second = repository.draft_revision().first_or_fail().await?;

    app.travel(1.day());

    app.post(closure(&repository))
        .acting_as(&manager)
        .await
        .assert_redirect();

    // Closing leaves the revisions alone.
    assert_eq!(repository.revisions().count().await?, 2);
    assert_eq!(repository.draft_revision().first_or_fail().await?.id, second.id);

    repository
        .edit_schema(|schema| schema.add_node(text("Email"), support::first()))
        .await?;

    app.travel(1.day());

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    let repository = fresh(&repository).await?;
    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("the repository keeps a published revision");

    assert_eq!(published.id, second.id);
    assert_eq!(published.published_at, repository.published_at);
    assert_eq!(
        first.fresh().await?.expect("the revision exists").published_at,
        first.published_at
    );
    assert_eq!(repository.revisions().count().await?, 3);
    assert_eq!(repository.draft_revision().first_or_fail().await?.published_at, None);

    Ok(())
}

#[laravel::test]
async fn a_repository_has_a_single_draft_revision(_app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().create().await?;

    let second_draft = create!(RepositoryRevision {
        repository: &repository
    })
    .await;

    assert!(second_draft.is_err());

    Ok(())
}

#[laravel::test]
async fn deleting_a_repository_deletes_its_revisions(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().closed() { organization: &organization }).await?;

    app.delete(manage(&repository))
        .acting_as(&manager)
        .await
        .assert_redirect();

    app.assert_database_count("repository_revisions", 0).await;

    Ok(())
}

/// Where the organization's members build the form of the repository.
fn form(repository: &Repository) -> String {
    format!("/repositories/{}/schema", repository.id)
}

/// Where they look back on what its publications changed of it.
fn history(repository: &Repository) -> String {
    format!("/repositories/{}/revisions", repository.id)
}

#[laravel::test]
async fn the_history_tells_what_each_publication_changed_of_the_form(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let mut repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;
    let name = repository
        .edit_schema(|schema| schema.add_node(text("Name"), support::first()))
        .await?;

    // A form that was never published has no history, whatever its draft holds.
    app.get(form(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_history", false);
    app.get(history(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Revisions")
        .equals("organization.id", organization.id)
        .has_count("revisions", 0)
        .equals("can.update", true);

    publish(&mut repository).await?;
    app.travel(1.day());

    repository
        .edit_schema_against_published(|schema, published| {
            schema.update_node(&name, text("Full name"), published)?;
            schema.add_node(text("Email"), support::first())
        })
        .await?;

    // The changes that are still a draft are not part of it.
    app.get(form(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_history", true);
    app.get(history(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 1)
        .equals("revisions.0.number", 1)
        .has_count("revisions.0.changes", 2)
        .equals("revisions.0.changes.0.change", "added")
        .equals("revisions.0.changes.0.label", "Page")
        .equals("revisions.0.changes.1.change", "added")
        .equals("revisions.0.changes.1.label", "Name");

    publish(&mut repository).await?;
    app.travel(1.day());

    // Reopened as it was closed, the repository publishes nothing: the revision it had tells of it.
    app.post(closure(&repository))
        .acting_as(&manager)
        .await
        .assert_redirect();
    publish(&mut fresh(&repository).await?).await?;

    app.get(history(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.state", "published")
        .has_count("revisions", 2)
        .equals("revisions.0.number", 2)
        .has_count("revisions.0.state_changes", 2)
        .equals("revisions.0.state_changes.0.state", "closed")
        .equals("revisions.0.state_changes.1.state", "published")
        .has_count("revisions.0.changes", 2)
        .equals("revisions.0.changes.0.change", "added")
        .equals("revisions.0.changes.0.label", "Email")
        .equals("revisions.0.changes.1.change", "changed")
        .equals("revisions.0.changes.1.properties.0.property", "label")
        .equals("revisions.0.changes.1.properties.0.before", "Name")
        .equals("revisions.1.number", 1)
        // Its first publication is the revision itself.
        .has_count("revisions.1.state_changes", 0)
        .has_count("revisions.1.changes", 2)
        .equals("revisions.1.changes.1.label", "Name");

    Ok(())
}

#[laravel::test]
async fn reviewers_see_the_history_of_a_form_too(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let reviewer = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&reviewer) { organization: &organization }).await?;
    let draft = create!(Repository::factory().with_form() { organization: &organization }).await?;
    let published = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    draft.assign(&team).await?;
    published.assign(&team).await?;

    // Where they review its applications, which leads there once there is a history.
    let review = |repository: &Repository| format!("/repositories/{}/applications", repository.id);

    app.get(review(&draft))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_history", false);
    app.get(review(&published))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_history", true);

    // They don't build the form, and are not sent back to where it is.
    app.get(history(&published))
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("revisions", 1)
        .equals("can.update", false);
    app.get(form(&published)).acting_as(&reviewer).await.assert_not_found();

    app.get(history(&published))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}
