use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Invites, Organization, OrganizationInvitation, User};
use crate::policies::OrganizationInvitationPolicy;

/// Makes the user a member, as the invitation sent to them asks.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    invitation: OrganizationInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(OrganizationInvitationPolicy::answer, &invitation)
        .await?;

    organization.accept(&invitation, &user).await?;

    Notice::InvitationAccepted.flash()?;

    Ok(redirect!(organizations::show, &organization))
}
