pub mod confirmation;
pub mod emails;
pub mod locale;
pub mod other_sessions;
pub mod passkeys;
pub mod password;
pub mod security;
pub mod sessions;
pub mod tokens;
pub mod two_factor;

use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::render_page;
use crate::models::{User, UserEmail};

/// Where users choose their language and manage their email addresses. What signs them in is on
/// `security::show`.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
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

    Ok(render_page("Profile/Show", lang::get!("Profile"), props! { emails }))
}
