use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Organization, Repository, User};
use crate::policies::RepositoryPolicy;

/// The history of the form: what each publication of the repository changed of it, for its
/// managers and its reviewers.
pub async fn index(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::view_history, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    Ok(inertia::render(
        "Repositories/Revisions",
        props! {
            repository => json!({ "id": repository.id, "name": repository.name, "state": repository.state }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            revisions => repository.history().await?,
            // Whoever manages the repository came from where its form is built, and goes back there.
            can => json!({ "update": user.can(RepositoryPolicy::update, &repository).await? }),
        },
    ))
}
