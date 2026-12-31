use laravel::auth::TwoFactor;
use laravel::hash::Password;
use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile::confirmation as identity;
use crate::http::handlers::profile::two_factor::reveal_codes;
use crate::http::handlers::sessions::two_factor::as_typed;
use crate::mail::TwoFactorEnabled;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct FirstCode {
    #[validate(required)]
    code: Password,
}

/// Turns two-factor authentication on, once the authenticator shows that it took the secret. The
/// user is told by email, as it is what signing in asks for from now on.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
    session: Session,
    Valid(input): Valid<FirstCode>,
) -> laravel::Result<Redirect> {
    identity::require(&session)?;

    two_factor.confirm(&as_typed(&input.code)).await?;

    reveal_codes(&session);

    mail::to(&user).queue(TwoFactorEnabled::now()?).await?;

    Notice::TwoFactorEnabled.flash()?;

    Ok(Redirect::back())
}
