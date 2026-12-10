use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::repositories::paths;
use crate::models::{Repository, RepositoryPath, User};
use crate::policies::RepositoryPolicy;

/// Makes the path the repository's canonical one.
pub async fn store(
    user: Authenticated<User>,
    repository: Repository,
    repository_path: RepositoryPath,
) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    repository.promote(&repository_path).await?;

    Notice::PathPromoted.flash()?;

    Ok(redirect!(paths::index, &repository))
}
