use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;

use super::{changed_meanwhile, ensure_of};
use crate::http::Notice;
use crate::http::handlers::repositories::applications;
use crate::models::{Application, Repository, Team, User, UserAgent};
use crate::policies::ApplicationPolicy;

#[laravel::input]
#[validate(authorize(ApplicationPolicy::review, route))]
pub struct HandOver {
    #[validate(label = "team")]
    team_id: Uuid,
}

/// Moves the application to another team of its repository, which its answers no longer take it from.
/// The reviewer may not be in it, so they are taken back to the applications they review.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
    user_agent: UserAgent,
    Valid(input): Valid<HandOver>,
) -> laravel::Result<Redirect> {
    ensure_of(&repository, &application).await?;

    if !application.can_be_handed_over() {
        return changed_meanwhile();
    }

    let team = repository
        .teams_to_hand_over_to(&application)
        .filter(Team::id.eq(input.team_id))
        .first()
        .await?;
    let Some(team) = team else {
        invalid!(team_id => lang::get!("Choose another of the repository's teams, with at least one member."));
    };

    application.move_to(&team, &user, &user_agent).await?;

    Notice::ApplicationMoved.flash()?;

    Ok(redirect!(applications::index, &repository))
}
