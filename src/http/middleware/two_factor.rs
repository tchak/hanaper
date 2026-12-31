use laravel::http::{Method, Next, Request, Response, middleware};
use laravel::lang;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile::two_factor;
use crate::models::User;

/// Holds a user without two-factor authentication at its setup, on their way to what the members
/// of organizations and teams do: a password that leaked mustn't be all it takes to read the
/// applications of other people. Whoever was a member before it was asked for sets it up here too.
#[middleware]
pub async fn require_two_factor(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if user.has_two_factor() {
        return Ok(next.run(request).await);
    }

    if request.expects_json() {
        return Err(laravel::abort_with(
            403,
            lang::get!("Set up two-factor authentication first."),
        ));
    }

    // A form that was sent isn't sent again: the user goes back to the page it was on.
    let after = match request.method() {
        &Method::GET => Some(request.full_url()),
        _ => session.previous_url(),
    };

    Notice::TwoFactorRequired.flash()?;

    Ok(two_factor::setup_before(after.as_deref())?.into_response())
}
