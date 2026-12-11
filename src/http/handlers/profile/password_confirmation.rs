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

/// Refuses a session whose user hasn't given their password in the last few minutes.
pub fn require(session: &Session) -> laravel::Result<()> {
    let recent = session
        .get::<i64>(CONFIRMED_AT)
        .is_some_and(|confirmed_at| laravel::now().timestamp().as_second() - confirmed_at <= MINUTES_VALID * 60);

    if recent {
        Ok(())
    } else {
        Err(laravel::abort_with(403, "Confirm your password first."))
    }
}

/// A confirmation serves once.
pub fn forget(session: &Session) {
    session.forget(CONFIRMED_AT);
}
