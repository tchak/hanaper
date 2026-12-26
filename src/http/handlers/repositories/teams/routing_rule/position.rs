use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::repositories::teams;
use crate::models::{Repository, Team};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct PositionInput {
    /// The place of the rule among those of the repository, from 0.
    #[validate(required, max_value(1000))]
    position: u32,
}

/// Puts the rule at another place: the first rule that an application meets has it.
pub async fn update(
    repository: Repository,
    team: Team,
    Valid(input): Valid<PositionInput>,
) -> laravel::Result<Redirect> {
    repository.move_routing_rule(&team, input.position as usize).await?;

    Notice::RoutingRuleMoved.flash()?;

    Ok(redirect!(teams::index, &repository))
}
