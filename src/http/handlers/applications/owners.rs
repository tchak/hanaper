use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Application, ApplicationInvitation, ApplicationOwnership, Invitation, Organization, User};
use crate::policies::ApplicationPolicy;

/// The people who own the application, and those they invited to own it with them.
pub async fn index(user: Authenticated<User>, application: Application) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::manage_owners, &application).await?;

    let repository = application.repository().await?;
    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let owners: Vec<_> = application
        .ownerships()
        .with(ApplicationOwnership::user)
        .order_by(ApplicationOwnership::created_at)
        .order_by(ApplicationOwnership::id)
        .get()
        .await?
        .iter()
        .map(|ownership| {
            json!({
                "id": ownership.id,
                "user_id": ownership.user_id,
                "email": ownership.user.email,
            })
        })
        .collect();

    let invitations: Vec<_> = application
        .invitations()
        .order_by(ApplicationInvitation::email)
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
        "Applications/Owners",
        props! {
            application => json!({ "id": application.id }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": organization.name }),
            owners,
            invitations,
        },
    ))
}
