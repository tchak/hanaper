use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::repositories;
use crate::http::{Notice, render_page};
use crate::models::{Organization, Repository, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct Closing {
    #[validate(label = "drafts once closed")]
    accepts_drafts_once_closed: bool,
}

/// How the repository closes, however it is closed: see `closure` for closing it at once.
pub async fn edit(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    Ok(render_page(
        "Repositories/Closing",
        lang::get!("Closing of :name", name = repository.name),
        props! {
            repository => json!({
                "id": repository.id,
                "name": repository.name,
                "accepts_drafts_once_closed": repository.accepts_drafts_once_closed,
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
        },
    ))
}

pub async fn update(repository: Repository, Valid(input): Valid<Closing>) -> laravel::Result<Redirect> {
    repository.set_closing(input.accepts_drafts_once_closed).await?;

    Notice::ClosingUpdated.flash()?;

    Ok(redirect!(repositories::show, &repository))
}
