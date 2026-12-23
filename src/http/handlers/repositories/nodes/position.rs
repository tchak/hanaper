use laravel::prelude::*;

use crate::http::handlers::repositories::nodes::NodeParams;
use crate::http::handlers::repositories::schema;
use crate::http::{Notice, notice};
use crate::models::Repository;
use crate::models::schema::{NodeId, NodeKind, Position};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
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

    let (is_page, incomplete, opened_first_page, lost_fills) = repository
        .edit_schema(|schema| {
            let before = schema.clone();
            let incomplete = schema.move_node(&params.node, position)?;
            let moved = schema.node(&params.node);
            let is_page = moved.is_some_and(|node| node.attributes.kind == NodeKind::Page);

            Ok((
                is_page,
                incomplete,
                schema.opened_first_page(&before),
                schema.lost_fills(&before, None),
            ))
        })
        .await?;

    match incomplete.is_empty() {
        // Nothing in the form shows that the condition is gone, unlike those left to complete.
        _ if opened_first_page => Notice::PageMovedFirstPageOpened.flash()?,
        true if is_page => Notice::PageMoved.flash()?,
        true => Notice::NodeMoved.flash()?,
        false => Notice::NodeMovedConditionsIncomplete.flash()?,
    }

    if lost_fills {
        notice::flash_lost_fills()?;
    }

    Ok(redirect!(schema::show, &repository))
}
