use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::applications;
use crate::models::{Application, ApplicationInvitation, Invites, User};
use crate::policies::ApplicationInvitationPolicy;

/// Makes the user an owner, as the invitation sent to them asks.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    application: Application,
    invitation: ApplicationInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationInvitationPolicy::answer, &invitation).await?;

    application.accept(&invitation, &user).await?;

    Notice::InvitationAccepted.flash()?;

    Ok(redirect!(applications::show, &application))
}
