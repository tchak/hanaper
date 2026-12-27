use app::http::Notice;
use app::models::schema::{Audience, NodeAttributes, NodeKind};
use app::models::{Organization, Repository, RepositoryState, RepositoryTransition, Team, User, UserAgent};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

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

/// Where the organization's members manage the repository.
fn manage(repository: &Repository) -> String {
    format!("/repositories/{}", repository.id)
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
        .flash("notice", Notice::RepositoryPublished);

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
        .flash("notice", Notice::RepositoryClosed);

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
        .flash("notice", Notice::RepositoryReopened);

    let reopened = fresh(&repository).await?;

    assert_eq!(reopened.state, RepositoryState::Published);
    // Reopening dates the repository again, and the last closure stays on record.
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
    app.post(confirmed(&published).await?)
        .acting_as(&manager)
        .await
        .assert_conflict();
    app.post(closure(&closed)).acting_as(&manager).await.assert_forbidden();

    assert_eq!(fresh(&draft).await?.state, RepositoryState::Draft);
    assert_eq!(fresh(&published).await?.published_at, published.published_at);
    assert_eq!(fresh(&closed).await?.closed_at, closed.closed_at);

    Ok(())
}

#[test]
fn a_repository_only_goes_through_the_valid_transitions() {
    use RepositoryState::{Closed, Draft, Published};

    let states = [Draft, Published, Closed];
    let valid = [(Draft, Published), (Published, Closed), (Closed, Published)];

    for from in states {
        for to in states {
            assert_eq!(from.can_become(to), valid.contains(&(from, to)), "{from:?} -> {to:?}");
        }
    }
}

#[laravel::test]
async fn a_change_of_state_is_logged_as_a_transition(app: Application) -> laravel::Result<()> {
    const BROWSER: &str = "Mozilla/5.0 (Macintosh) Firefox/140.0";

    let (organization, manager) = organization_and_manager().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_form() { organization: &organization }).await?;

    // Creating a repository is no transition.
    assert_eq!(repository.transitions().count().await?, 0);

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .header("user-agent", BROWSER)
        .await
        .assert_redirect();

    let mut published = fresh(&repository).await?;

    app.travel(1.day());

    app.post(closure(&repository))
        .acting_as(&manager)
        .header("user-agent", BROWSER)
        .await
        .assert_redirect();

    app.travel(1.day());

    // A closure that is refused is none: the repository was closed since it was read.
    assert!(published.close(&manager, &UserAgent::new("Firefox")).await.is_err());

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .header("user-agent", BROWSER)
        .await
        .assert_redirect();

    let reopened = fresh(&repository).await?;
    let transitions = repository
        .transitions()
        .order_by(RepositoryTransition::created_at)
        .get()
        .await?;
    let states: Vec<_> = transitions
        .iter()
        .map(|transition| (transition.from_state, transition.to_state))
        .collect();

    assert_eq!(
        states,
        [
            (RepositoryState::Draft, RepositoryState::Published),
            (RepositoryState::Published, RepositoryState::Closed),
            (RepositoryState::Closed, RepositoryState::Published),
        ]
    );

    for transition in &transitions {
        assert_eq!(transition.user_id, Some(manager.id));
        assert_eq!(transition.user_agent, BROWSER);
    }

    // The repository was closed and reopened as it was published: on the same revision.
    for transition in &transitions[1..] {
        assert_eq!(transition.repository_revision_id, transitions[0].repository_revision_id);
    }
    assert_eq!(Some(transitions[1].created_at), reopened.closed_at);
    assert_eq!(Some(transitions[2].created_at), reopened.published_at);

    Ok(())
}

#[laravel::test]
async fn publishing_the_changes_to_a_form_is_no_transition(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;
    let email = NodeAttributes {
        label: "Email".to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind: NodeKind::Text {
            required: false,
            max_length: None,
        },
    };

    repository
        .edit_schema(|schema| schema.add_node(email, support::first()))
        .await?;

    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(repository.revisions().count().await?, 3);
    assert_eq!(repository.transitions().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn changes_of_state_are_throttled_together(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;

    for _ in 0..5 {
        app.post(closure(&repository))
            .acting_as(&manager)
            .await
            .assert_redirect();
        app.post(confirmed(&repository).await?)
            .acting_as(&manager)
            .await
            .assert_redirect();
    }

    app.post(closure(&repository))
        .acting_as(&manager)
        .await
        .assert_too_many_requests();
    app.post(confirmed(&repository).await?)
        .acting_as(&manager)
        .await
        .assert_too_many_requests();

    // Closed and reopened as it was over and over, the repository published nothing more.
    assert_eq!(fresh(&repository).await?.state, RepositoryState::Published);
    assert_eq!(repository.revisions().count().await?, 2);
    assert_eq!(repository.transitions().count().await?, 11);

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
    draft.assign(&team).await?;
    published.assign(&team).await?;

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

    app.get(format!("{}/publication/create", manage(&draft)))
        .acting_as(&member)
        .await
        .assert_not_found();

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

#[laravel::test]
async fn a_repository_is_deleted_as_it_is_now(app: Application) -> laravel::Result<()> {
    let applicant = User::factory().create().await?;

    // Each of them changed after the request read it.
    let published = Repository::factory().create().await?;
    let mut current = fresh(&published).await?;
    update!(current {
        state: RepositoryState::Published
    })
    .await?;
    let applied_to = Repository::factory().create().await?;
    let mut current = fresh(&applied_to).await?;
    app::models::Application::start(&applied_to, &applicant).await?;
    // Closed, so that only its application, which is no longer a test, stands in the way.
    update!(current {
        state: RepositoryState::Closed
    })
    .await?;

    for repository in [published, applied_to] {
        let id = repository.id;

        assert!(repository.delete_and_release_paths().await.is_err());
        app.assert_database_has("repositories", json!({ "id": id })).await;
    }

    Ok(())
}
