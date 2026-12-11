pub mod submission;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::Notice;
use crate::models::{Application, Repository, RepositoryPath, RepositoryRevision, Team, User};
use crate::policies::{ApplicationPolicy, RepositoryPolicy};

const PER_PAGE: u64 = 25;

/// The user's applications, the latest first, a page at a time.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let applications = Application::with_owner(&user)
        .with(Application::repository_revision.with(RepositoryRevision::repository.with(Repository::organization)))
        .order_by(Application::created_at.desc())
        .order_by(Application::id.desc())
        .paginate(PER_PAGE)
        .await?
        .map(|application| {
            let repository = &application.repository_revision.repository;

            json!({
                "id": application.id,
                "state": application.state,
                "created_at": application.created_at,
                "repository": repository.name,
                "organization": repository.organization.name,
            })
        });

    Ok(inertia::render("Applications/Index", props! { applications }))
}

pub async fn show(Authenticated(user): Authenticated<User>, mut application: Application) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    application
        .load((
            Application::repository_revision.with(RepositoryRevision::repository.with(Repository::organization)),
            Application::team,
        ))
        .await?;

    let repository = &application.repository_revision.repository;
    let can_submit = user.can(ApplicationPolicy::submit, &application).await?;

    // The teams the application can be submitted to.
    let teams: Vec<_> = if can_submit {
        repository
            .teams()
            .query()
            .order_by(Team::name)
            .order_by(Team::id)
            .get()
            .await?
            .iter()
            .map(|team| json!({ "id": team.id, "name": team.name }))
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Applications/Show",
        props! {
            application => json!({
                "id": application.id,
                "state": application.state,
                "created_at": application.created_at,
                "submitted_at": application.submitted_at,
                "team": application.team.as_ref().map(|team| &team.name),
            }),
            repository => json!({
                "name": repository.name,
                "description": repository.description,
                "accepts_applications": repository.accepts_applications(),
            }),
            organization => json!({ "name": repository.organization.name }),
            teams,
            can => json!({ "submit": can_submit }),
        },
    ))
}

/// The page a repository's start link leads to, from which a user starts an application. An
/// alternative path leads to the canonical one, and not for good: it may be released later.
pub async fn create(user: Authenticated<User>, Params(slug): Params<String>) -> laravel::Result<Response> {
    let path = RepositoryPath::find_held(&slug).await?;
    let repository = path.repository.as_ref().expect("a path that is held has a repository");

    user.authorize(RepositoryPolicy::apply, repository).await?;

    if path.is_alternative() {
        return Ok(redirect!(create, repository.path().await?.slug).into_response());
    }

    Ok(inertia::render(
        "Applications/Create",
        props! {
            path => path.slug,
            accepts_applications => repository.accepts_applications(),
            repository => json!({
                "name": repository.name,
                "description": repository.description,
            }),
        },
    )
    .into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<Redirect> {
    let path = RepositoryPath::find_held(&slug).await?;
    let repository = path.repository.as_ref().expect("a path that is held has a repository");

    user.authorize(RepositoryPolicy::apply, repository).await?;

    let application = Application::start(repository, &user).await?;

    Notice::ApplicationStarted.flash()?;

    Ok(redirect!(show, &application))
}
