pub mod acceptance;
pub mod rejection;

use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::organizations::members;
use crate::models::{Invites, Organization, OrganizationInvitation, User};
use crate::policies::OrganizationPolicy;

pub async fn destroy(
    user: Authenticated<User>,
    organization: Organization,
    invitation: OrganizationInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    organization.cancel(&invitation).await?;

    Notice::InvitationCancelled.flash()?;

    Ok(redirect!(members::index, &organization))
}
