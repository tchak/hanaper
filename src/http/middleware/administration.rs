use laravel::auth::Auth;
use laravel::http::{Next, Request, Response, middleware};
use laravel::inertia;
use laravel::lang;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::sessions;
use crate::models::User;

/// Turns away whoever comes in the name of an account that is locked, however they got in: a
/// session that was open, a password, a passkey, the link of an email. Locking the account ended
/// its sessions and its tokens, and this keeps any other from lasting longer than a request.
#[middleware]
pub async fn refuse_locked(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if !auth.user().await?.is_some_and(|user| user.is_locked()) {
        return Ok(next.run(request).await);
    }

    let refusal = || laravel::abort_with(403, lang::get!("This account is locked."));

    // A token has no session to end.
    if auth.token().await?.is_some() {
        return Err(refusal());
    }

    auth.logout().await?;
    inertia::clear_history()?;

    if request.expects_json() {
        return Err(refusal());
    }

    Notice::AccountLocked.flash()?;

    Ok(redirect!(sessions::create).into_response())
}

/// Keeps the administration of the platform to its administrators. To anyone else, it isn't there.
#[middleware]
pub async fn require_administrator(
    Authenticated(user): Authenticated<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !user.is_administrator() {
        return Err(laravel::abort(404));
    }

    Ok(next.run(request).await)
}
