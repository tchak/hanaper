use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{Organization, OrganizationMembership, User};

#[laravel::input(fills = Organization)]
#[validate(authenticated)]
pub struct NewOrganization {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organizations = Organization::with_member(&user)
        .order_by(Organization::name)
        .order_by(Organization::id)
        .get()
        .await?;

    Ok(inertia::render("Organizations/Index", props! { organizations }))
}

pub async fn create() -> Page {
    inertia::render("Organizations/Create", props! {})
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewOrganization>,
) -> laravel::Result<Redirect> {
    create!(Organization {
        memberships: [OrganizationMembership { user: &user }],
        ..input
    })
    .await?;

    Ok(redirect!(index))
}
