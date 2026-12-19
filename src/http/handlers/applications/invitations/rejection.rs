use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::applications;
use crate::models::{Application, ApplicationInvitation, Invites, User};
use crate::policies::ApplicationInvitationPolicy;

/// Declines the invitation sent to the user, which keeps them from being invited again until it
/// expires.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    application: Application,
    invitation: ApplicationInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationInvitationPolicy::answer, &invitation).await?;

    application.decline(&invitation).await?;

    Notice::InvitationDeclined.flash()?;

    Ok(redirect!(applications::index))
}
