use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile::{self, confirmation};
use crate::mail::PrimaryEmailChanged;
use crate::models::{User, UserEmail};
use crate::policies::UserEmailPolicy;

/// Makes a confirmed address the primary one: the address the user signs in with and is written
/// to. The address it replaces is told, in case the change isn't the user's.
///
/// The primary address is where password reset links go, so changing it takes proving it is the
/// user: someone who got hold of a session mustn't be able to send those links to themselves.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    email: UserEmail,
) -> laravel::Result<Redirect> {
    user.authorize(UserEmailPolicy::update, &email).await?;
    confirmation::require(&session)?;

    if let Some(previous) = user.promote(&email).await? {
        mail::to(&previous).queue(PrimaryEmailChanged::new(&email)).await?;

        Notice::PrimaryEmailChanged.flash()?;
    }

    Ok(redirect!(profile::show))
}
