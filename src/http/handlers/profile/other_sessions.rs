use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::models::{User, UserSession};

/// Signs the user out of every browser but the one they are using.
pub async fn destroy(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    UserSession::query()
        .filter(UserSession::of(&user) & UserSession::id.ne(session.id()))
        .delete()
        .await?;

    Notice::OtherSessionsEnded.flash()?;

    Ok(redirect!(profile::security::show))
}
