use laravel::http::{Method, Next, Request, Response, middleware};
use laravel::lang;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile::two_factor;
use crate::models::User;

/// Holds a user without two-factor authentication at its setup, on their way to what the members
/// of organizations and teams do: a password that leaked mustn't be all it takes to read the
/// applications of other people. Whoever was a member before it was asked for sets it up here too.
/// So does an administrator, on their way to the accounts of the platform.
#[middleware]
pub async fn require_two_factor(
    Authenticated(user): Authenticated<User>,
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

    if user.is_administrator() {
        Notice::TwoFactorRequiredToAdminister.flash()?;
    } else {
        Notice::TwoFactorRequired.flash()?;
    }

    let setup = match request.method() {
        &Method::GET => two_factor::setup_before(Some(&request.full_url()))?,
        // A form that was sent isn't sent again: the user goes back to the page it was on, which
        // the browser names. The session only knows the last page it loaded whole.
        _ => two_factor::setup_before_redirect(Redirect::back())?,
    };

    Ok(setup.into_response())
}
