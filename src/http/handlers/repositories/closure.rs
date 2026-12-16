use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::repositories;
use crate::models::{Repository, User, UserAgent};
use crate::policies::RepositoryPolicy;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut repository: Repository,
    user_agent: UserAgent,
) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::close, &repository).await?;

    repository.close(&user, &user_agent).await?;

    Notice::RepositoryClosed.flash()?;

    Ok(redirect!(repositories::show, &repository))
}
