use laravel::auth::{Auth, Passwords};
use laravel::hash::Password;
use laravel::inertia::props;
use laravel::lang;
use laravel::mail;
use laravel::prelude::*;

use crate::http::handlers::{password_reset_links, sessions};
use crate::http::{Notice, render_page};
use crate::mail::PasswordChanged;
use crate::models::User;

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

    Ok(render_page(
        "PasswordResets/Create",
        lang::get!("Choose a new password"),
        props! { token, email },
    )
    .into_response())
}

/// Saves the new password, which signs the user out everywhere, then signs them in here, once
/// they have given a code if their account has two-factor authentication.
pub async fn store(
    passwords: Passwords<User>,
    auth: Auth<User>,
    Valid(input): Valid<PasswordReset>,
) -> laravel::Result<Redirect> {
    let mut user = passwords.reset(&input.email, &input.token, &input.password).await?;

    // The link was sent to the user's primary address: having it shows that they read the mail
    // sent there, which is what confirming an address asks.
    user.primary_email().await?.confirm(&mut user).await?;

    mail::to(&user).queue(PasswordChanged::now()?).await?;

    // The link shows that they read the mail of the account, not that they hold its authenticator.
    let signed_in = auth.login(&user).with_two_factor().await;

    // The notice is read in the language of the user rather than of the browser, unless a code is
    // asked for next: that page is a guest's, in the language of the browser.
    if signed_in.is_ok() {
        lang::set_locale(user.locale.code());
    }
    Notice::PasswordReset.flash()?;

    signed_in?;

    sessions::start(&user).await
}
