use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::schema::Unit;
use crate::models::{Organization, Repository, RepositoryRevision, Schema, User};
use crate::policies::RepositoryPolicy;

/// Where the organization's members edit the form the repository asks for: the schema of its
/// draft revision, with the nodes for the reviewers, which its managers get to see.
pub async fn show(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let draft = repository.draft_revision().first_or_fail().await?;
    let published = repository
        .published_revision()
        .value(RepositoryRevision::schema)
        .await?
        .unwrap_or_default();

    Ok(inertia::render(
        "Repositories/Schema",
        props! {
            repository => json!({ "id": repository.id, "name": repository.name, "state": repository.state }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            nodes => draft.schema.nodes(),
            // The nodes that were published for the reviewers only, which can't be opened to everyone.
            kept_to_reviewers => published.nodes_for_reviewers(),
            // The other types each node can be given, for those that can be given any.
            retypes => draft.schema.retypes(Some(&published)),
            // The type each node was published with, which the answers it was given have.
            published_types => published.node_types(),
            // The unit each number was published with, which it then keeps one that converts to.
            published_units => published.units(),
            // The units a number can be counted in, and what each is worth of the smallest of its dimension.
            units => Unit::ALL.map(|unit| json!({ "unit": unit, "dimension": unit.dimension(), "ratio": unit.ratio() })),
            has_history => repository.has_history(),
            limits => json!({
                "nodes": Schema::MAX_NODES,
                "section_depth": Schema::MAX_SECTION_DEPTH,
                "repeated_section_depth": Schema::MAX_REPEATED_SECTION_DEPTH,
                "inline_options": Schema::MAX_INLINE_OPTIONS,
                "decimals": Schema::MAX_DECIMALS,
            }),
        },
    ))
}
