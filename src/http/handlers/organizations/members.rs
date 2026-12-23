use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::render_page;
use crate::models::{Invitation, Organization, OrganizationInvitation, OrganizationMembership, User};
use crate::policies::OrganizationPolicy;

pub async fn index(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::view, &organization).await?;

    let members: Vec<_> = organization
        .memberships()
        .with(OrganizationMembership::user)
        .order_by(OrganizationMembership::created_at)
        .order_by(OrganizationMembership::id)
        .get()
        .await?
        .iter()
        .map(|membership| {
            json!({
                "id": membership.id,
                "user_id": membership.user_id,
                "email": membership.user.email,
            })
        })
        .collect();

    let invitations: Vec<_> = organization
        .invitations()
        .order_by(OrganizationInvitation::email)
        .get()
        .await?
        .iter()
        .map(OrganizationInvitation::for_inviters)
        .collect();

    Ok(render_page(
        "Organizations/Members",
        lang::get!("Members of :name", name = organization.name),
        props! { organization, members, invitations },
    ))
}
