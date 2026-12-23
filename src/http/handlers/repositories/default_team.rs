use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::repositories::teams;
use crate::models::{Repository, Team};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct DefaultTeam {
    #[validate(required, label = "team")]
    team_id: Uuid,
}

/// Makes one of the repository's teams the one submitted applications go to: see
/// `Repository::make_default`.
pub async fn update(repository: Repository, Valid(input): Valid<DefaultTeam>) -> laravel::Result<Redirect> {
    let team = repository
        .teams()
        .query()
        .filter(Team::id.eq(input.team_id))
        .first()
        .await?;

    let Some(team) = team else {
        invalid!(team_id => lang::get!("Choose one of the repository's teams."));
    };

    repository.make_default(&team).await?;

    Notice::DefaultTeamChanged.flash()?;

    Ok(redirect!(teams::index, &repository))
}
