use laravel::auth::{Auth, Passwords};
use laravel::hash::Password;
use laravel::inertia::{self, props};
use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::{password_reset_links, sessions};
use crate::mail::PasswordChanged;
use crate::models::{User, UserEmail};

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct PasswordReset {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password)]
    password: Password,
}

/// Where a reset link leads. A link that has expired or was used already sends the user back to
/// ask for another, before they type a new password for nothing.
#[laravel::auth::page(reset_password)]
pub async fn create(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetLink { email }): Query<ResetLink>,
) -> laravel::Result<Response> {
    if passwords.validate(&email, &token).await?.is_none() {
        Notice::ResetLinkInvalid.flash()?;

        return Ok(redirect!(password_reset_links::create).into_response());
    }

    Ok(inertia::render("PasswordResets/Create", props! { token, email }).into_response())
}

/// Saves the new password, which signs the user out everywhere, then signs them in here.
pub async fn store(
    passwords: Passwords<User>,
    auth: Auth<User>,
    Valid(input): Valid<PasswordReset>,
) -> laravel::Result<Redirect> {
    let mut user = passwords.reset(&input.email, &input.token, &input.password).await?;

    // The link was sent to the user's primary address: having it shows that they read the mail
    // sent there, which is what confirming an address asks.
    if let Some(mut email) = user.emails().filter(UserEmail::email.eq(&user.email)).first().await? {
        email.confirm(&mut user).await?;
    }

    mail::to(&user).queue(PasswordChanged::now()?).await?;

    auth.login(&user).await?;

    Notice::PasswordReset.flash()?;

    sessions::start(&user).await
}
