use app::models::{Organization, Repository, RepositoryState, Team, User};
use laravel::model::create;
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
async fn a_new_repository_is_a_draft(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;

    app.post(format!("/organizations/{}/repositories", organization.id))
        .acting_as(&manager)
        .form([("name", "engine"), ("path", "engine")])
        .await
        .assert_redirect();

    let repository = Repository::first_where(Repository::name.eq("engine"))
        .await?
        .expect("the repository is created");

    assert_eq!(repository.state, RepositoryState::Draft);
    assert_eq!(repository.published_at, None);
    assert_eq!(repository.closed_at, None);

    app.get(manage(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.state", "draft")
        // Publishing it takes a form first.
        .equals("has_changes", false)
        .equals("can.close", false);

    Ok(())
}

#[laravel::test]
async fn a_repository_is_published_closed_and_reopened(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_form() { organization: &organization }).await?;
    let page = manage(&repository);

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.state", "published")
        // The next draft starts from what was published.
        .equals("has_changes", false)
        .equals("can.close", true)
        .flash("notice", "repository_published");

    let published = fresh(&repository).await?;
    let first_published_at = published.published_at.expect("publishing dates the repository");

    assert_eq!(published.state, RepositoryState::Published);
    assert_eq!(published.closed_at, None);

    app.travel(1.day());

    app.post(closure(&repository))
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.state", "closed")
        .equals("can.close", false)
        .flash("notice", "repository_closed");

    let closed = fresh(&repository).await?;
    let closed_at = closed.closed_at.expect("closing dates the repository");

    assert_eq!(closed.state, RepositoryState::Closed);
    assert_eq!(closed.published_at, Some(first_published_at));
    assert!(closed_at > first_published_at);

    app.travel(1.day());

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .url(&page)
        .equals("repository.state", "published")
        .flash("notice", "repository_reopened");

    let reopened = fresh(&repository).await?;

    assert_eq!(reopened.state, RepositoryState::Published);
    // Reopening is publishing again, and the last closure stays on record.
    assert!(reopened.published_at.expect("reopening dates the repository") > closed_at);
    assert_eq!(reopened.closed_at, Some(closed_at));

    Ok(())
}

#[laravel::test]
async fn a_repository_only_moves_to_the_next_state(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let draft = create!(Repository::factory() { organization: &organization }).await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    let closed = create!(Repository::factory().closed() { organization: &organization }).await?;

    app.post(closure(&draft)).acting_as(&manager).await.assert_forbidden();
    app.post(publication(&published))
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.post(closure(&closed)).acting_as(&manager).await.assert_forbidden();

    assert_eq!(fresh(&draft).await?.state, RepositoryState::Draft);
    assert_eq!(fresh(&published).await?.published_at, published.published_at);
    assert_eq!(fresh(&closed).await?.closed_at, closed.closed_at);

    Ok(())
}

#[laravel::test]
async fn only_organization_members_change_the_state(app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let member = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&member) { organization: &organization }).await?;

    let draft = create!(Repository::factory() { organization: &organization }).await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    draft.teams().attach(&team).await?;
    published.teams().attach(&team).await?;

    // Reviewing a repository's applications isn't managing it.
    app.post(publication(&draft))
        .acting_as(&member)
        .await
        .assert_not_found();
    app.post(closure(&published))
        .acting_as(&member)
        .await
        .assert_not_found();

    app.post(publication(&draft))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(closure(&published))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.get(manage(&draft)).acting_as(&member).await.assert_not_found();

    assert_eq!(fresh(&draft).await?.state, RepositoryState::Draft);
    assert_eq!(fresh(&published).await?.state, RepositoryState::Published);

    Ok(())
}

#[laravel::test]
async fn a_published_repository_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let draft = create!(Repository::factory() { organization: &organization }).await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    let closed = create!(Repository::factory().closed() { organization: &organization }).await?;

    for (repository, deletable) in [(&draft, true), (&published, false), (&closed, true)] {
        app.get(format!("{}/edit", manage(repository)))
            .acting_as(&manager)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("can.delete", deletable);
    }

    app.delete(manage(&published))
        .acting_as(&manager)
        .await
        .assert_forbidden();

    app.assert_model_exists(&published).await;

    for repository in [&draft, &closed] {
        app.delete(manage(repository))
            .acting_as(&manager)
            .await
            .assert_redirect();

        app.assert_model_missing(repository).await;
    }

    Ok(())
}
