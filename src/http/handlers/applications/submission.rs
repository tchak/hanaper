use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::applications;
use crate::models::{Application, Repository, Team, User, UserAgent};
use crate::policies::ApplicationPolicy;

#[laravel::input]
#[validate(authorize(ApplicationPolicy::submit, route))]
pub struct Submission {
    /// The team of the repository the application is submitted to.
    #[validate(required, label = "team")]
    team_id: Uuid,
}

/// Thanks the owners for their application once it is submitted. A draft is still to be filled in,
/// on its own page.
pub async fn show(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    if application.can_be_submitted() {
        return Ok(redirect!(applications::show, &application).into_response());
    }

    let mut repository = application.repository().await?;
    repository.load(Repository::organization).await?;

    Ok(inertia::render(
        "Applications/Submission",
        props! {
            application => json!({ "id": application.id }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": repository.organization.name }),
        },
    )
    .into_response())
}

/// Submits the draft, which is merged as the application's first sequence: see
/// `Application::submit`. What its answers lack is refused by field.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut application: Application,
    user_agent: UserAgent,
    Valid(input): Valid<Submission>,
) -> laravel::Result<Redirect> {
    let team = application
        .repository()
        .await?
        .teams()
        .query()
        .filter(Team::id.eq(input.team_id))
        .first()
        .await?;

    let Some(team) = team else {
        invalid!(team_id => "Choose one of the repository's teams.");
    };

    application.submit(&user, &user_agent, &team).await?;

    Ok(redirect!(show, &application))
}
