use laravel::mail;
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::mail::ConfirmEmailAddress;
use crate::models::{User, UserEmail};
use crate::policies::UserEmailPolicy;

/// Sends the confirmation link again.
pub async fn store(Authenticated(user): Authenticated<User>, email: UserEmail) -> laravel::Result<Redirect> {
    user.authorize(UserEmailPolicy::update, &email).await?;

    if !email.is_confirmed() {
        mail::to(&email.email).queue(ConfirmEmailAddress::new(&email)?).await?;

        Notice::VerificationLinkSent.flash()?;
    }

    Ok(redirect!(profile::show))
}

/// Where the confirmation link leads. A link that has expired, was changed, or is for an address
/// that isn't the user's (any more) brings them to their profile, where they can ask for another.
pub async fn show(
    Authenticated(mut user): Authenticated<User>,
    Params(id): Params<Uuid>,
    request: Request,
) -> laravel::Result<Redirect> {
    let email = if request.has_valid_signature() {
        user.emails().filter(UserEmail::id.eq(id)).first().await?
    } else {
        None
    };

    match email {
        Some(mut email) => {
            email.confirm(&mut user).await?;

            Notice::EmailVerified.flash()?;
        }
        None => Notice::VerificationLinkInvalid.flash()?,
    }

    Ok(redirect!(profile::show))
}
