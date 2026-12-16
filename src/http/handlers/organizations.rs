pub mod invitations;
pub mod members;
pub mod memberships;
pub mod path_availability;
pub mod path_suggestion;
pub mod repositories;
pub mod teams;

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::http::{Notice, SingleLine};
use crate::models::{Organization, OrganizationMembership, Repository, User};
use crate::policies::OrganizationPolicy;

#[laravel::input(fills = Organization)]
#[validate(authenticated)]
pub struct NewOrganization {
    #[validate(required, max_length(255), SingleLine)]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

#[laravel::input(fills = Organization)]
#[validate(authorize(OrganizationPolicy::update, route("organization")))]
pub struct OrganizationChanges {
    #[validate(required, max_length(255), SingleLine)]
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

pub async fn show(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::view, &organization).await?;

    let repositories = organization
        .repositories()
        .order_by(Repository::name)
        .order_by(Repository::id)
        .get()
        .await?;

    Ok(inertia::render(
        "Organizations/Show",
        props! { organization, repositories },
    ))
}

pub async fn edit(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    Ok(inertia::render("Organizations/Edit", props! { organization }))
}

pub async fn update(
    mut organization: Organization,
    Valid(input): Valid<OrganizationChanges>,
) -> laravel::Result<Redirect> {
    update!(organization { ..input }).await?;

    Notice::OrganizationUpdated.flash()?;

    Ok(redirect!(show, &organization))
}
