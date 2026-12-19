pub mod invitations;
pub mod members;
pub mod memberships;
pub mod path_suggestion;
pub mod repositories;
pub mod teams;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::{Notice, SingleLine};
use crate::models::{Organization, OrganizationInvitation, OrganizationMembership, Repository, User};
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
#[validate(authorize(OrganizationPolicy::update, route))]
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

    let confirmed = user.confirmed_addresses().await?;

    let invitations: Vec<_> = OrganizationInvitation::waiting_for(&user)
        .with((OrganizationInvitation::organization, OrganizationInvitation::invited_by))
        .order_by(OrganizationInvitation::created_at)
        .order_by(OrganizationInvitation::id)
        .get()
        .await?
        .iter()
        .map(|invitation| {
            json!({
                "id": invitation.id,
                "email": invitation.email,
                // Only a confirmed address's invitations can be answered.
                "confirmed": confirmed.contains(&invitation.email),
                "expires_at": invitation.expires_at,
                "invited_by": invitation.invited_by.as_ref().map(|inviter| &inviter.email),
                "organization": { "id": invitation.organization_id, "name": invitation.organization.name },
            })
        })
        .collect();

    Ok(inertia::render(
        "Organizations/Index",
        props! { organizations, invitations },
    ))
}

pub async fn create() -> Page {
    inertia::render("Organizations/Create", props! {})
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewOrganization>,
) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        user.locked().await?;

        let created = Organization::query()
            .filter(Organization::created_by_id.eq(user.id))
            .count()
            .await?;

        if created >= Organization::MAX_PER_CREATOR {
            invalid!(name => format!("You can't create more than {} organisations.", Organization::MAX_PER_CREATOR));
        }

        create!(Organization {
            created_by_id: user.id,
            memberships: [OrganizationMembership { user: &user }],
            ..input
        })
        .await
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
