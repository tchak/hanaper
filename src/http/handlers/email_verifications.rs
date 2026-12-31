use laravel::auth::{EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::db;
use laravel::inertia::props;
use laravel::lang;
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::profile::two_factor;
use crate::http::handlers::{organizations, sessions};
use crate::http::{Notice, render_page};
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn create(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(organizations::index, ()).into_response();
    }

    render_page(
        "EmailVerifications/Create",
        lang::get!("Confirm your email address"),
        props! {},
    )
    .into_response()
}

pub async fn store(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(organizations::index, ()));
    }

    verification.send_link(&user).await?;

    Notice::VerificationLinkSent.flash()?;

    Ok(Redirect::back())
}

#[laravel::auth::page(verify_email)]
pub async fn show(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    let verified = db::transaction(async |_| {
        let mut user = verification.verify().await?;

        // The link is for the user's primary address, which has a row of its own to keep in step.
        user.primary_email().await?.confirm(&mut user).await?;

        Ok(user)
    })
    .await;

    let user = match verified {
        Ok(user) => user,
        Err(error) if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() => {
            Notice::VerificationLinkInvalid.flash()?;

            return Ok(redirect!(create));
        }
        Err(error) => return Err(error),
    };

    Notice::EmailVerified.flash()?;

    let start = sessions::start(&user).await?;

    // Offered once, on the way in: the user skips it, and finds it again on their profile.
    if user.has_two_factor() {
        Ok(start)
    } else {
        two_factor::setup_before_redirect(start)
    }
}
