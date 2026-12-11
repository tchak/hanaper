use laravel::hash::Password;
use laravel::prelude::*;

const CONFIRMED_AT: &str = "password_confirmed_at";
const MINUTES_VALID: i64 = 5;

#[laravel::input]
#[validate(authenticated)]
pub struct PasswordConfirmation {
    #[validate(required, current_password)]
    current_password: Password,
}

/// Lets the session do, for a few minutes, what only someone who knows the password may do.
pub async fn store(session: Session, Valid(_): Valid<PasswordConfirmation>) -> Redirect {
    session.put(CONFIRMED_AT, laravel::now().timestamp().as_second());

    Redirect::back()
}

pub fn is_recent(session: &Session) -> bool {
    session
        .get::<i64>(CONFIRMED_AT)
        .is_some_and(|confirmed_at| laravel::now().timestamp().as_second() - confirmed_at <= MINUTES_VALID * 60)
}

/// A confirmation serves once.
pub fn forget(session: &Session) {
    session.forget(CONFIRMED_AT);
}
