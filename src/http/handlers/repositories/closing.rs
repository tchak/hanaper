use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::repositories;
use crate::http::{Notice, render_page};
use crate::models::{Organization, Repository, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct Closing {
    #[validate(label = "automatic closing")]
    closes_automatically: bool,
    #[validate(label = "closing time")]
    closes_at: Option<Timestamp>,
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
                "closes_at": repository.closes_at,
                // A closed repository has no closing time to set until it is reopened.
                "is_closed": !repository.accepts_applications(),
                "accepts_drafts_once_closed": repository.accepts_drafts_once_closed,
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
        },
    ))
}

pub async fn update(repository: Repository, Valid(input): Valid<Closing>) -> laravel::Result<Redirect> {
    let closes_at = match input.closes_at.filter(|_| input.closes_automatically) {
        None if input.closes_automatically => {
            invalid!(closes_at => lang::get!("Choose the day and the time the repository closes."))
        }
        Some(closes_at) if closes_at <= laravel::now().timestamp() => {
            invalid!(closes_at => lang::get!("The closing time has to be in the future."))
        }
        closes_at => closes_at,
    };

    repository
        .set_closing(closes_at, input.accepts_drafts_once_closed)
        .await?;

    Notice::ClosingUpdated.flash()?;

    Ok(redirect!(repositories::show, &repository))
}
