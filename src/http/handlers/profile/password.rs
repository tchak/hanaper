use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile::{self, confirmation};
use crate::mail::PasswordChanged;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct PasswordChange {
    #[validate(required, password)]
    password: Password,
}

/// Changing the password takes proving it is the user, so that someone who got hold of a session
/// can't lock them out. It signs the user out everywhere else, and tells them by email in case the
/// change isn't theirs.
pub async fn update(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<PasswordChange>,
) -> laravel::Result<Redirect> {
    confirmation::require(&session)?;

    auth.update_password(&input.password).await?;

    mail::to(&user).queue(PasswordChanged::now()?).await?;

    Notice::PasswordChanged.flash()?;

    Ok(redirect!(profile::security::show))
}
