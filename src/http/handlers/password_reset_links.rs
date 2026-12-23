use laravel::auth::Passwords;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::Notice;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgottenPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

pub async fn create() -> Page {
    inertia::render("PasswordResetLinks/Create", props! {})
}

/// Emails a reset link to the account that signs in with the address, if there is one. The answer
/// reads the same when there isn't. It isn't kept secret all the same: this takes less time, and
/// signing up tells that an address is taken.
pub async fn store(passwords: Passwords<User>, Valid(input): Valid<ForgottenPassword>) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&input.email).await?;

    Notice::ResetLinkSent.flash()?;

    Ok(Redirect::back())
}
