use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::repositories::nodes::NodeParams;
use crate::http::handlers::repositories::schema;
use crate::models::Repository;
use crate::models::schema::{NodeId, Position};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct NewPosition {
    #[validate(max_length(20))]
    parent: Option<NodeId>,
    #[validate(max_length(20))]
    after: Option<NodeId>,
}

/// Moves the node: first in its new parent, or right after one of the parent's nodes.
pub async fn update(
    repository: Repository,
    Params(params): Params<NodeParams>,
    Valid(input): Valid<NewPosition>,
) -> laravel::Result<Redirect> {
    let position = Position {
        parent: input.parent,
        after: input.after,
    };

    let incomplete = repository
        .edit_schema(|schema| schema.move_node(&params.node, position))
        .await?;

    match incomplete.is_empty() {
        true => Notice::NodeMoved.flash()?,
        false => Notice::NodeMovedConditionsIncomplete.flash()?,
    }

    Ok(redirect!(schema::show, &repository))
}
