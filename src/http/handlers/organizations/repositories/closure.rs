use laravel::model::update;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::organizations::repositories;
use crate::models::{Repository, RepositoryState, User};
use crate::policies::RepositoryPolicy;

pub async fn store(user: Authenticated<User>, mut repository: Repository) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::close, &repository).await?;

    update!(repository {
        state: RepositoryState::Closed,
        closed_at: laravel::now(),
    })
    .await?;

    Notice::RepositoryClosed.flash()?;

    Ok(redirect!(repositories::show, repository.organization_id, &repository))
}
