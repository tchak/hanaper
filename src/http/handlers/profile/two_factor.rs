pub mod confirmation;
pub mod recovery_codes;
pub mod replacement;

use laravel::auth::TwoFactor;
use laravel::http::header::LOCATION;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::mail;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::profile::confirmation as identity;
use crate::http::{Notice, render_page};
use crate::mail::TwoFactorDisabled;
use crate::models::User;

/// Set, for the next page only, once the recovery codes are new: they are shown then, and never
/// again.
const CODES_REVEALED: &str = "two_factor.codes_revealed";

#[laravel::query]
pub struct Asked {
    /// Where the user was going when they were sent here, or offered to come.
    next: Option<String>,
    /// Whether they were offered to come, and so may go on without it.
    #[default]
    optional: bool,
}

/// Where users set two-factor authentication up, right after they confirmed their address or later
/// from their profile, and where they manage it afterwards.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
    session: Session,
    Query(asked): Query<Asked>,
) -> laravel::Result<Page> {
    let setup = match two_factor.pending()? {
        Some(setup) => Some(json!({ "qr_code": setup.qr_code_svg()?, "key": setup.secret() })),
        None => None,
    };

    let must_keep = user.must_keep_two_factor().await?;
    let revealed = session.get::<bool>(CODES_REVEALED).unwrap_or(false);
    let recovery_codes = user
        .two_factor
        .as_ref()
        .filter(|_| revealed)
        .map(|credentials| credentials.recovery_codes().to_vec());

    Ok(render_page(
        "Profile/TwoFactor",
        lang::get!("Two-factor authentication"),
        props! {
            enabled_at => user.two_factor.as_ref().map(|credentials| credentials.enabled_at()),
            setup,
            recovery_codes,
            must_keep,
            next => asked.next.filter(|next| is_local(next)),
            // Whoever was held on their way to a page would only be sent back here.
            can_skip => asked.optional && !must_keep,
        },
    ))
}

/// Starts the setup: the page then shows the secret for an authenticator to take, which
/// `confirmation::store` checks that it did.
pub async fn store(two_factor: TwoFactor<User>, session: Session) -> laravel::Result<Redirect> {
    identity::require(&session)?;

    two_factor.enable().await?;

    Ok(Redirect::back())
}

/// Gives a setup up, or turns two-factor authentication off, which an administrator and a member
/// of an organization or of a team can't do. The user is told by email, in case it isn't them.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    two_factor: TwoFactor<User>,
    session: Session,
) -> laravel::Result<Redirect> {
    if !user.has_two_factor() {
        two_factor.disable().await?;

        return Ok(Redirect::back());
    }

    identity::require(&session)?;

    if user.must_keep_two_factor().await? {
        return Err(laravel::abort_with(
            409,
            if user.is_administrator() {
                lang::get!("Administrators of the platform can't turn two-factor authentication off.")
            } else {
                lang::get!("Members of an organisation or of a team can't turn two-factor authentication off.")
            },
        ));
    }

    two_factor.disable().await?;

    mail::to(&user).queue(TwoFactorDisabled::now()?).await?;

    Notice::TwoFactorDisabled.flash()?;

    Ok(Redirect::back())
}

/// Sends the user to the setup, which leads on to where they were going: `after` is that page, as
/// the application itself named it.
pub fn setup_before(after: Option<&str>) -> laravel::Result<Redirect> {
    Ok(Redirect::to(match after.and_then(path_of) {
        Some(next) => route!(show, next = next)?,
        None => route!(show)?,
    }))
}

/// As `setup_before`, for where a redirect leads.
pub fn setup_before_redirect(redirect: Redirect) -> laravel::Result<Redirect> {
    setup_before(destination(&redirect.into_response()))
}

/// Offers the setup to a user on their way somewhere, who may skip it and go on.
pub fn offer_before(redirect: Redirect) -> laravel::Result<Redirect> {
    Ok(Redirect::to(
        match destination(&redirect.into_response()).and_then(path_of) {
            Some(next) => route!(show, next = next, optional = "true")?,
            None => route!(show, optional = "true")?,
        },
    ))
}

fn destination(response: &Response) -> Option<&str> {
    response.headers().get(LOCATION)?.to_str().ok()
}

/// Has the next page show the recovery codes, which have just been made.
fn reveal_codes(session: &Session) {
    session.flash(CODES_REVEALED, true);
}

/// The path and the query of one of the application's own URLs.
fn path_of(url: &str) -> Option<&str> {
    let path = match url.split_once("://") {
        Some((_, rest)) => &rest[rest.find('/')?..],
        None => url,
    };

    is_local(path).then_some(path)
}

/// Whether a link leads to a page of the application. What a browser takes for another site's
/// doesn't, and it reads an address without its tabs and line breaks: the page links to whatever
/// its address asks for.
fn is_local(path: &str) -> bool {
    path.starts_with('/') && !path[1..].starts_with(['/', '\\']) && !path.contains(char::is_control)
}
