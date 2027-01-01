pub mod invitations;
pub mod members;
pub mod memberships;
pub mod path_suggestion;
pub mod repositories;
pub mod teams;

use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::creator_request;
use crate::http::{NoAddress, Notice, SingleLine, render_page};
use crate::models::{Organization, OrganizationInvitation, OrganizationMembership, Repository, User};
use crate::policies::OrganizationPolicy;

#[laravel::input(fills = Organization)]
#[validate(authorize(OrganizationPolicy::create))]
pub struct NewOrganization {
    #[validate(required, max_length(255), SingleLine, NoAddress)]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

#[laravel::input(fills = Organization)]
#[validate(authorize(OrganizationPolicy::update, route))]
pub struct OrganizationChanges {
    #[validate(required, max_length(255), SingleLine, NoAddress)]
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
                "expires_at": invitation.expires_at,
                "invited_by": invitation.invited_by.as_ref().map(|inviter| &inviter.email),
                "organization": { "id": invitation.organization_id, "name": invitation.organization.name },
            })
        })
        .collect();

    Ok(render_page(
        "Organizations/Index",
        lang::get!("Organisations"),
        props! { organizations, invitations },
    ))
}

/// The form of a new organization, or the way to ask for it for a user no administrator has let
/// create one yet.
pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if !user.may_create_organizations() {
        return Ok(redirect!(creator_request::create).into_response());
    }

    Ok(render_page("Organizations/Create", lang::get!("Add organisation"), props! {}).into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewOrganization>,
) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        // An administrator may have stopped them since the request loaded them.
        user.locked().await?.authorize(OrganizationPolicy::create, ()).await?;

        let created = Organization::query()
            .filter(Organization::created_by_id.eq(user.id))
            .count()
            .await?;

        if created >= Organization::MAX_PER_CREATOR {
            invalid!(name => lang::get!("You can't create more than :max organisations.", max = Organization::MAX_PER_CREATOR));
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

    Ok(render_page(
        "Organizations/Show",
        &organization.name,
        props! { organization, repositories },
    ))
}

pub async fn edit(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    Ok(render_page(
        "Organizations/Edit",
        lang::get!("Edit organisation"),
        props! { organization },
    ))
}

pub async fn update(
    mut organization: Organization,
    Valid(input): Valid<OrganizationChanges>,
) -> laravel::Result<Redirect> {
    update!(organization { ..input }).await?;

    Notice::OrganizationUpdated.flash()?;

    Ok(redirect!(show, &organization))
}
