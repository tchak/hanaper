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
        .get()
        .await?
        .into_iter()
        .find(|other| other.key() == key)
        .ok_or_else(|| laravel::abort_with(404, "This session has already ended."))?;

    if other.id == session.id() {
        return Err(laravel::abort_with(409, "Sign out to end the session you are using."));
    }

    other.delete().await?;

    Notice::SessionEnded.flash()?;

    Ok(redirect!(profile::show))
}
