use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::organizations::repositories;
use crate::models::{Repository, Team, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct Assignment {
    #[validate(required)]
    team_id: Uuid,
}

pub async fn store(repository: Repository, Valid(input): Valid<Assignment>) -> laravel::Result<Redirect> {
    let team = Team::query()
        .filter(Team::id.eq(input.team_id))
        .filter(Team::organization_id.eq(repository.organization_id))
        .first()
        .await?;

    let Some(team) = team else {
        invalid!(team_id => "Choose a team of the repository's organisation.");
    };

    if repository.teams().query().filter(Team::id.eq(team.id)).exists().await? {
        invalid!(team_id => "This team is already assigned to the repository.");
    }

    repository.teams().attach(&team).await?;

    Notice::TeamAssigned.flash()?;

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, repository: Repository, team: Team) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    repository.teams().detach(&team).await?;

    Notice::TeamUnassigned.flash()?;

    Ok(redirect!(repositories::show, repository.organization_id, &repository))
}
