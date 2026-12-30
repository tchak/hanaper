use laravel::inertia::props;
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::applications;
use crate::http::render_application_page;
use crate::models::{Application, Repository, User, UserAgent};
use crate::policies::ApplicationPolicy;

/// Thanks the owners for their application once it is submitted. A draft is still to be filled in,
/// on its own page.
pub async fn show(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    if application.can_be_submitted() {
        return Ok(redirect!(applications::show, &application).into_response());
    }

    let mut repository = application.repository().first_or_fail().await?;
    repository.load(Repository::organization).await?;

    Ok(render_application_page(
        "Applications/Submission",
        lang::get!("Application to :name submitted", name = repository.name),
        &repository,
        props! {
            application => json!({ "id": application.id, "state": application.state }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": repository.organization.name }),
        },
    )
    .into_response())
}

/// Submits the draft to the team its answers send it to, merged as the application's first
/// sequence: see `Application::submit`. What its answers lack is refused by field.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut application: Application,
    user_agent: UserAgent,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::submit, &application).await?;

    application.submit(&user, &user_agent).await?;

    Ok(redirect!(show, &application))
}
