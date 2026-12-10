use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::repositories;
use crate::models::{Organization, Repository, User};
use crate::policies::OrganizationPolicy;

#[laravel::input(fills = Repository)]
#[validate(authorize(OrganizationPolicy::update, route("organization")))]
pub struct NewRepository {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

pub async fn create(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    Ok(inertia::render("Repositories/Create", props! { organization }))
}

pub async fn store(organization: Organization, Valid(input): Valid<NewRepository>) -> laravel::Result<Redirect> {
    // The repository and its draft revision are created together or not at all.
    let repository = db::transaction(async |_| {
        create!(Repository {
            organization: &organization,
            ..input
        })
        .await
    })
    .await?;

    Ok(redirect!(repositories::show, &repository))
}
