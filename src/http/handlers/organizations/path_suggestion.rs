use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{Organization, RepositoryPath, User};
use crate::policies::OrganizationPolicy;

#[laravel::query]
pub struct Named {
    #[default]
    name: String,
}

/// Suggests the path of a repository that is being named: an available one made from its name.
pub async fn show(
    user: Authenticated<User>,
    organization: Organization,
    Query(named): Query<Named>,
) -> laravel::Result<Json<Value>> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    let slug = RepositoryPath::suggest(&named.name, organization.id).await?;

    Ok(Json(json!({ "slug": slug })))
}
