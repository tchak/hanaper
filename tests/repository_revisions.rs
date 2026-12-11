use app::models::schema::{Audience, NodeAttributes, NodeKind, Position};
use app::models::{Organization, Repository, RepositoryRevision, Schema, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

/// An organization and one of its members, who gets to manage its repositories.
async fn organization_and_manager() -> laravel::Result<(Organization, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((organization, manager))
}

async fn fresh(repository: &Repository) -> laravel::Result<Repository> {
    Ok(repository.fresh().await?.expect("the repository exists"))
}

/// Where the organization's members manage the repository.
fn manage(repository: &Repository) -> String {
    format!(
        "/organizations/{}/repositories/{}",
        repository.organization_id, repository.id
    )
}

fn labelled(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        kind,
    }
}

fn publication(repository: &Repository) -> String {
    format!("{}/publication", manage(repository))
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
    assert!(revisions[0].is_draft());
    assert_eq!(revisions[0].schema, Schema::default());
    assert_eq!(repository.draft_revision().first_or_fail().await?.id, revisions[0].id);
    assert!(repository.published_revision().first().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn publishing_a_repository_publishes_its_draft_revision(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_reviewers() { organization: &organization }).await?;
    let first = repository.draft_revision().first_or_fail().await?;

    app.post(publication(&repository))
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
    assert!(draft.is_draft());
    assert_eq!(repository.revisions().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn the_next_draft_starts_from_the_schema_that_was_published(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_reviewers() { organization: &organization }).await?;
    let mut first = repository.draft_revision().first_or_fail().await?;

    let mut schema = Schema::default();
    let identity = schema
        .add_node(labelled("Identity", NodeKind::Section), Position::default())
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

    app.post(publication(&repository))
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
async fn reopening_a_repository_publishes_its_draft_revision(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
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

    app.travel(1.day());

    app.post(publication(&repository))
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
    assert!(repository.draft_revision().first_or_fail().await?.is_draft());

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
