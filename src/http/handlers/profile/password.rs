use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::mail::PasswordChanged;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct PasswordChange {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password)]
    password: Password,
}

/// Changing the password signs the user out everywhere else, and tells them by email in case the
/// change isn't theirs.
pub async fn update(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PasswordChange>,
) -> laravel::Result<Redirect> {
    auth.update_password(&input.password).await?;

    mail::to(&user).queue(PasswordChanged::now()?).await?;

    Notice::PasswordChanged.flash()?;

    Ok(redirect!(profile::show))
}
