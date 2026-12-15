use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::applications;
use crate::models::{Application, Team, User, UserAgent};
use crate::policies::ApplicationPolicy;

#[laravel::input]
#[validate(authorize(ApplicationPolicy::submit, route("application")))]
pub struct Submission {
    /// The team of the repository the application is submitted to.
    #[validate(required, label = "team")]
    team_id: Uuid,
}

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

    Notice::ApplicationSubmitted.flash()?;

    Ok(redirect!(applications::show, &application))
}
