use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::repositories;
use crate::http::{Notice, render_page};
use crate::models::{OnSubmission, Organization, Repository, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct Submission {
    #[validate(label = "submission")]
    on_submission: OnSubmission,
}

/// What becomes of the applications to the repository once they are submitted.
pub async fn edit(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    Ok(render_page(
        "Repositories/Submission",
        lang::get!("Submission to :name", name = repository.name),
        props! {
            repository => json!({
                "id": repository.id,
                "name": repository.name,
                "on_submission": repository.on_submission,
                // What keeps an application from being approved on its own.
                "requires_review": repository.active_schema().await?.requires_review(),
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
        },
    ))
}

pub async fn update(repository: Repository, Valid(input): Valid<Submission>) -> laravel::Result<Redirect> {
    repository.set_on_submission(input.on_submission).await?;

    Notice::SubmissionUpdated.flash()?;

    Ok(redirect!(repositories::show, &repository))
}
