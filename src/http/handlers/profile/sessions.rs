use laravel::lang;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::models::{User, UserSession};

/// Signs the user out of another browser, named by its session's key.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Params(key): Params<String>,
) -> laravel::Result<Redirect> {
    let other = UserSession::query()
        .filter(UserSession::of(&user))
        .pluck(UserSession::id)
        .await?
        .into_iter()
        .find(|id| UserSession::key_of(id) == key)
        .ok_or_else(|| laravel::abort_with(404, lang::get!("This session has already ended.")))?;

    if other == session.id() {
        return Err(laravel::abort_with(
            409,
            lang::get!("Sign out to end the session you are using."),
        ));
    }

    UserSession::query().filter(UserSession::id.eq(other)).delete().await?;

    Notice::SessionEnded.flash()?;

    Ok(redirect!(profile::security::show))
}
