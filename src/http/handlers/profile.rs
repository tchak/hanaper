pub mod emails;
pub mod other_sessions;
pub mod password;
pub mod sessions;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{User, UserEmail, UserSession};

/// Where users manage their email addresses, change their password and see the browsers they are
/// signed in from.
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

    Ok(inertia::render("Profile/Show", props! { emails, sessions }))
}
