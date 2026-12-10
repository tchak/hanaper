use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::organizations::repositories;
use crate::models::{Repository, RepositoryState, User};
use crate::policies::RepositoryPolicy;

/// Publishes a draft, or reopens a closed repository.
pub async fn store(user: Authenticated<User>, mut repository: Repository) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::publish, &repository).await?;

    let reopening = repository.state == RepositoryState::Closed;

    repository.publish().await?;

    if reopening {
        Notice::RepositoryReopened.flash()?;
    } else {
        Notice::RepositoryPublished.flash()?;
    }

    Ok(redirect!(repositories::show, repository.organization_id, &repository))
}
