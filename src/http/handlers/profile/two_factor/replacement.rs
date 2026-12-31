use laravel::auth::TwoFactor;
use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile::confirmation as identity;
use crate::mail::TwoFactorDisabled;
use crate::models::User;

/// Starts the setup over, for a user who changes phone or authenticator: the framework pairs one
/// only with an account that has none. The one before stops working at once, so a member of an
/// organization or of a team is held at the setup until the new one works.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
    session: Session,
) -> laravel::Result<Redirect> {
    identity::require(&session)?;

    if !user.has_two_factor() {
        return Err(laravel::abort(404));
    }

    two_factor.disable().await?;
    two_factor.enable().await?;

    mail::to(&user).queue(TwoFactorDisabled::now()?).await?;

    Notice::TwoFactorReplaced.flash()?;

    Ok(Redirect::back())
}
