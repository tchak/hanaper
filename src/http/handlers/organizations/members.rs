use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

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
        .map(|invitation| {
            json!({
                "id": invitation.id,
                "email": invitation.email,
                "expires_at": invitation.expires_at,
                "expired": invitation.is_expired(),
                "declined_at": invitation.declined_at,
            })
        })
        .collect();

    Ok(inertia::render(
        "Organizations/Members",
        props! { organization, members, invitations },
    ))
}
