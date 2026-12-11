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
/// is the same when there isn't, so it doesn't tell who has an account.
pub async fn store(passwords: Passwords<User>, Valid(input): Valid<ForgottenPassword>) -> laravel::Result<Redirect> {
    passwords.send_reset_link(&input.email).await?;

    Notice::ResetLinkSent.flash()?;

    Ok(Redirect::back())
}
