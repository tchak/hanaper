use laravel::auth::Passwords;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::http::{Notice, render_page};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgottenPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

pub async fn create() -> Page {
    render_page(
        "PasswordResetLinks/Create",
        lang::get!("Forgot your password?"),
        props! {},
    )
}

/// Emails a reset link to the account that signs in with the address, if there is one. The answer
/// reads the same when there isn't. It isn't kept secret all the same: this takes less time, and
/// signing up tells that an address is taken.
///
/// Each link makes the one before it void, so an address is sent only so many: whoever keeps asking
/// for another's would leave them none that lasts long enough to be used.
pub async fn store(passwords: Passwords<User>, Valid(input): Valid<ForgottenPassword>) -> laravel::Result<Redirect> {
    let key = format!("reset-link:{}", input.email);

    if rate_limit::attempt(&key, Limit::per_hour(3)).await?.is_ok() {
        passwords.send_reset_link(&input.email).await?;
    }

    Notice::ResetLinkSent.flash()?;

    Ok(Redirect::back())
}
