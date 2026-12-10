use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::Notice;
use crate::models::{Application, Repository, RepositoryRevision, User};

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let applications: Vec<_> = Application::with_owner(&user)
        .with(Application::repository_revision.with(RepositoryRevision::repository.with(Repository::organization)))
        .order_by(Application::created_at.desc())
        .order_by(Application::id.desc())
        .get()
        .await?
        .iter()
        .map(|application| {
            let repository = &application.repository_revision.repository;

            json!({
                "id": application.id,
                "state": application.state,
                "created_at": application.created_at,
                "repository": repository.name,
                "organization": repository.organization.name,
            })
        })
        .collect();

    Ok(inertia::render("Applications/Index", props! { applications }))
}

/// The page a repository's start link leads to, from which a user starts an application.
pub async fn create(Params(path): Params<String>) -> laravel::Result<Page> {
    let repository = Repository::find_by_path(&path).await?;

    Ok(inertia::render(
        "Applications/Create",
        props! {
            path,
            accepts_applications => repository.accepts_applications(),
            repository => json!({
                "name": repository.name,
                "description": repository.description,
            }),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(path): Params<String>,
) -> laravel::Result<Redirect> {
    let repository = Repository::find_by_path(&path).await?;

    Application::start(&repository, &user).await?;

    Notice::ApplicationStarted.flash()?;

    Ok(redirect!(index))
}
