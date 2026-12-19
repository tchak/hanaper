use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Invites, Organization, OrganizationInvitation, User};
use crate::policies::OrganizationInvitationPolicy;

/// Declines the invitation sent to the user, which keeps them from being invited again until it
/// expires.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    invitation: OrganizationInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(OrganizationInvitationPolicy::answer, &invitation)
        .await?;

    organization.decline(&invitation).await?;

    Notice::InvitationDeclined.flash()?;

    Ok(redirect!(organizations::index))
}
