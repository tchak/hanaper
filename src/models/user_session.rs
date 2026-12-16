use laravel::db::Condition;
use laravel::model::model;
use laravel::prelude::Dates;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::models::User;

/// A browser a user is signed in from: a row of the `sessions` table, which the framework's
/// `database` session driver writes. The application only reads these rows and deletes them.
#[model(table = "sessions")]
pub struct UserSession {
    /// What the browser's cookie holds. It is the browser's proof of being signed in, so it never
    /// leaves the server: see `key`.
    #[serde(skip)]
    pub id: String,
    pub user_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    #[serde(skip)]
    pub payload: String,
    pub last_activity: Timestamp,
}

/// What a session's user agent says about the browser it comes from.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Device {
    pub browser: Option<String>,
    pub system: Option<String>,
    /// A phone or a tablet, rather than a computer.
    pub mobile: bool,
}

impl UserSession {
    /// How long a guest can be away before their session is forgotten.
    const GUEST_HOURS: i64 = 2;

    pub fn of(user: &User) -> Condition {
        UserSession::user_id.eq(user.id)
    }

    /// Sessions that were used recently enough to still be signed in. The framework deletes the
    /// others, but only now and then.
    pub fn is_active() -> Condition {
        let lifetime = *laravel::config().session.lifetime;
        let idle_since = laravel::now()
            .timestamp()
            .checked_sub(lifetime)
            .unwrap_or(Timestamp::MIN);

        UserSession::last_activity.ge(idle_since)
    }

    /// Sessions nobody is signed in with, and that haven't been used for a while.
    pub fn is_idle_guest() -> Condition {
        let idle_since = laravel::now().minus(Self::GUEST_HOURS.hours()).timestamp();

        UserSession::user_id.is_null() & UserSession::last_activity.lt(idle_since)
    }

    /// What the browser may know the session by, in place of its ID.
    pub fn key(&self) -> String {
        Self::key_of(&self.id)
    }

    pub fn key_of(id: &str) -> String {
        Sha256::digest(id).iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn device(&self) -> Device {
        let agent = self.user_agent.as_deref().unwrap_or_default();
        let parsed = woothee::parser::Parser::new().parse(agent);
        let known =
            |value: &str| (!value.is_empty() && value != woothee::woothee::VALUE_UNKNOWN).then(|| value.to_owned());

        match parsed {
            Some(result) => Device {
                browser: known(result.name),
                system: known(result.os).map(|system| match system.as_str() {
                    "Mac OSX" => "macOS".to_owned(),
                    _ => system,
                }),
                mobile: matches!(result.category, "smartphone" | "mobilephone"),
            },
            None => Device {
                browser: None,
                system: None,
                mobile: false,
            },
        }
    }
}
