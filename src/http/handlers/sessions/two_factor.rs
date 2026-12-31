use laravel::auth::TwoFactor;
use laravel::hash::Password;
use laravel::inertia::props;
use laravel::lang;
use laravel::prelude::*;

use crate::http::handlers::sessions;
use crate::http::{Notice, render_page};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(required)]
    code: Password,
}

/// Asks whoever gave the password of an account with two-factor authentication for a code of its
/// authenticator, or one of its recovery codes. They have ten minutes, then sign in again.
#[laravel::auth::page(two_factor_challenge)]
pub async fn create(two_factor: TwoFactor<User>) -> laravel::Result<Response> {
    if two_factor.challenged_user().await?.is_none() {
        Notice::SignInExpired.flash()?;

        return Ok(redirect!(sessions::create).into_response());
    }

    Ok(render_page(
        "Sessions/TwoFactor",
        lang::get!("Enter your authentication code"),
        props! {},
    )
    .into_response())
}

/// Signs the user in, once the code is the right one. The framework allows an account five tries a
/// minute, and takes each code once.
pub async fn store(two_factor: TwoFactor<User>, Valid(input): Valid<Challenge>) -> laravel::Result<Redirect> {
    let user = two_factor.challenge(&input.code).await?;

    sessions::start(&user).await
}
