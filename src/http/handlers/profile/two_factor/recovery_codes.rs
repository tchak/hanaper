use laravel::auth::TwoFactor;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile::confirmation as identity;
use crate::http::handlers::profile::two_factor::reveal_codes;
use crate::models::User;

/// Replaces the recovery codes, for a user who lost them or used them up: the ones before no
/// longer sign in.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
    session: Session,
) -> laravel::Result<Redirect> {
    identity::require(&session)?;

    if !user.has_two_factor() {
        return Err(laravel::abort(404));
    }

    two_factor.regenerate_recovery_codes().await?;

    reveal_codes(&session);

    Notice::RecoveryCodesRegenerated.flash()?;

    Ok(Redirect::back())
}
