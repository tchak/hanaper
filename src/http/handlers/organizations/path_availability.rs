use laravel::prelude::*;
use laravel::str::Uuid;
use serde_json::{Value, json};

use crate::models::{Organization, Repository, RepositoryPath, User};
use crate::policies::OrganizationPolicy;

#[laravel::query]
pub struct Candidate {
    #[default]
    slug: String,
    /// The draft repository whose path is being changed, which may keep the slug it has.
    repository: Option<Uuid>,
}

/// Tells the form where a path is being typed whether a repository of the organization can take it.
pub async fn show(
    user: Authenticated<User>,
    organization: Organization,
    Query(candidate): Query<Candidate>,
) -> laravel::Result<Json<Value>> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    let holder = match candidate.repository {
        Some(id) => {
            organization
                .repositories()
                .filter(Repository::id.eq(id))
                .first()
                .await?
        }
        None => None,
    };

    let available = RepositoryPath::is_available(&candidate.slug, organization.id, holder.as_ref()).await?;

    Ok(Json(json!({ "available": available })))
}
