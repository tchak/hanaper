pub mod confirmation;
pub mod emails;
pub mod locale;
pub mod other_sessions;
pub mod passkeys;
pub mod password;
pub mod sessions;
pub mod tokens;

use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::render_page;
use crate::models::{Passkey, User, UserEmail, UserSession};

/// Where users manage their email addresses, their password and passkeys, and see the browsers
/// they are signed in from.
pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let mut emails = user.emails().order_by(UserEmail::created_at).get().await?;

    // The primary address comes first, then the others in the order they were added.
    emails.sort_by_key(|email| !email.is_primary_of(&user));

    let emails: Vec<_> = emails
        .iter()
        .map(|email| {
            json!({
                "id": email.id,
                "email": email.email,
                "primary": email.is_primary_of(&user),
                "confirmed": email.is_confirmed(),
            })
        })
        .collect();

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
        "Profile/Show",
        lang::get!("Profile"),
        props! { emails, passkeys, sessions },
    ))
}
