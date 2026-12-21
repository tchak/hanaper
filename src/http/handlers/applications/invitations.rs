pub mod acceptance;
pub mod rejection;

use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::applications::owners;
use crate::models::{Application, ApplicationInvitation, Invites, User};
use crate::policies::ApplicationPolicy;

pub async fn destroy(
    user: Authenticated<User>,
    application: Application,
    invitation: ApplicationInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::manage_owners, &application).await?;

    application.cancel(&invitation).await?;

    Notice::InvitationCancelled.flash()?;

    Ok(redirect!(owners::index, &application))
}
