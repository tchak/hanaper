use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Repository, User};
use crate::policies::RepositoryPolicy;

/// The history of the form: what each publication of the repository changed of it. For its
/// managers, like the form itself, as it tells of the nodes that are for the reviewers.
pub async fn index(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    Ok(inertia::render(
        "Repositories/Revisions",
        props! {
            repository => json!({ "id": repository.id, "name": repository.name, "state": repository.state }),
            revisions => repository.history().await?,
        },
    ))
}
