use laravel::auth::Auth;
use laravel::inertia::props;
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::applications;
use crate::http::render_page;
use crate::models::{RepositoryPath, RepositoryStatistics, User};
use crate::policies::RepositoryPolicy;

/// What applicants can expect of the repository the path leads to, for anyone to see.
pub async fn show(auth: Auth<User>, Params(slug): Params<String>) -> laravel::Result<Response> {
    let path = RepositoryPath::find_held(&slug).await?;
    let repository = path.holder()?;

    auth.authorize(RepositoryPolicy::view_statistics, repository).await?;

    if path.is_alternative() {
        return Ok(redirect!(show, repository.path().await?.slug).into_response());
    }

    Ok(render_page(
        "Applications/Statistics",
        lang::get!("Statistics of :name", name = repository.name),
        props! {
            start_url => route!(applications::create, &path.slug)?,
            repository => json!({ "name": repository.name }),
            statistics => RepositoryStatistics::of(repository).await?,
        },
    )
    .into_response())
}
