use laravel::auth::MustVerifyEmail;
use laravel::console::{Console, command};

use crate::models::User;

/// Make a user an administrator of the platform.
///
/// The first administrator is made here, and so is one when no other is left to make them.
/// Administrators make the others, and take the role back, from the application.
#[command("admin:add")]
pub async fn add_administrator(
    /// An email address of their account, whose primary one has to be confirmed.
    email: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let email = email.trim().to_lowercase();

    let Some(mut user) = User::with_address(&email).await? else {
        console.error(format!("No account has the address `{email}`."));

        return Ok(1);
    };

    if !user.has_verified_email() {
        console.error(format!("`{}` has yet to confirm its primary address.", user.email));

        return Ok(1);
    }

    if user.is_locked() {
        console.error(format!(
            "`{}` is locked, so it can't administer the platform.",
            user.email
        ));

        return Ok(1);
    }

    if user.make_administrator(None).await? {
        console.success(format!("`{}` now administers the platform.", user.email));
    } else {
        console.info(format!("`{}` administers the platform already.", user.email));
    }

    Ok(0)
}
