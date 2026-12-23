pub mod passkey;

use laravel::hash::Password;
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::User;

/// When the session's user last proved it was them, by password or by passkey.
pub const CONFIRMED_AT: &str = "identity_confirmed_at";
const MINUTES_VALID: i64 = 5;

#[laravel::input]
#[validate(authenticated)]
pub struct PasswordConfirmation {
    #[validate(required, current_password)]
    current_password: Password,
}

/// Whether the session may do what takes proving it is its user, and how the user can prove it.
pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Json<Value>> {
    let has_passkeys = user.passkeys().exists().await?;

    Ok(Json(
        json!({ "confirmed": is_recent(&session), "has_passkeys": has_passkeys }),
    ))
}

/// Lets the session do, for a few minutes, what only the user may do.
pub async fn store(session: Session, Valid(_): Valid<PasswordConfirmation>) -> Json<Value> {
    confirm(&session);

    Json(json!({}))
}

/// Notes that the session's user has just proved it was them.
pub fn confirm(session: &Session) {
    session.put(CONFIRMED_AT, laravel::now().timestamp().as_second());
}

/// Refuses a session whose user hasn't proved it was them in the last few minutes, by password or
/// by passkey: someone who got hold of a session mustn't be able to take the account over.
pub fn require(session: &Session) -> laravel::Result<()> {
    if is_recent(session) {
        Ok(())
    } else {
        Err(laravel::abort_with(403, lang::get!("Confirm it's you first.")))
    }
}

fn is_recent(session: &Session) -> bool {
    session
        .get::<i64>(CONFIRMED_AT)
        .is_some_and(|confirmed_at| laravel::now().timestamp().as_second() - confirmed_at <= MINUTES_VALID * 60)
}
