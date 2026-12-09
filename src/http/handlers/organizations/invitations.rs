use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Organization, OrganizationInvitation, User};
use crate::policies::OrganizationPolicy;

pub async fn destroy(
    user: Authenticated<User>,
    organization: Organization,
    invitation: OrganizationInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    invitation.delete().await?;

    Notice::InvitationCancelled.flash()?;

    Ok(redirect!(organizations::show, &organization))
}
