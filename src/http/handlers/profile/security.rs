use laravel::auth::MustVerifyEmail;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::render_page;
use crate::models::{Passkey, User, UserSession};

/// Where users change their password, manage their passkeys, find whether two-factor
/// authentication is on, and see the browsers they are signed in from.
pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let passkeys = user.passkeys().order_by(Passkey::created_at).get().await?;

    let current = UserSession::key_of(&session.id());

    let mut sessions = UserSession::query()
        .filter(UserSession::of(&user) & UserSession::is_active())
        .order_by(UserSession::last_activity.desc())
        .get()
        .await?;

    // The one being used comes first, then the most recently used.
    sessions.sort_by_key(|session| session.key() != current);

    let sessions: Vec<_> = sessions
        .iter()
        .map(|session| {
            json!({
                "key": session.key(),
                "device": session.device(),
                "ip_address": session.ip_address,
                "last_active_at": session.last_activity,
                "current": session.key() == current,
            })
        })
        .collect();

    Ok(render_page(
        "Profile/Security",
        lang::get!("Account security"),
        props! {
            // Both take an address that is confirmed: see the routes.
            is_verified => user.has_verified_email(),
            two_factor_enabled_at => user.two_factor.as_ref().map(|credentials| credentials.enabled_at()),
            passkeys,
            sessions,
        },
    ))
}
