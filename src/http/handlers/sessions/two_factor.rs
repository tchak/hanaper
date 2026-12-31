use laravel::auth::TwoFactor;
use laravel::hash::Password;
use laravel::inertia::props;
use laravel::lang;
use laravel::mail;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::http::handlers::sessions;
use crate::http::{Notice, render_page};
use crate::mail::WrongCodesEntered;
use crate::models::User;

/// The wrong codes an account is allowed in a day, whoever enters them. The framework allows five
/// a minute, which finds a code that works in a month or two: this makes it decades.
const WRONG_CODES: Limit = Limit::per_day(20);

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(required)]
    code: Password,
}

/// Asks whoever gave the password of an account with two-factor authentication for a code of its
/// authenticator, or one of its recovery codes. They have ten minutes, then sign in again.
#[laravel::auth::page(two_factor_challenge)]
pub async fn create(two_factor: TwoFactor<User>) -> laravel::Result<Response> {
    if two_factor.challenged_user().await?.is_none() {
        return Ok(expired()?.into_response());
    }

    Ok(render_page(
        "Sessions/TwoFactor",
        lang::get!("Enter your authentication code"),
        props! {},
    )
    .into_response())
}

/// Signs the user in, once the code is the right one. The framework takes each code once.
pub async fn store(two_factor: TwoFactor<User>, Valid(input): Valid<Challenge>) -> laravel::Result<Redirect> {
    let Some(challenged) = two_factor.challenged_user().await? else {
        return expired();
    };

    let key = format!("two-factor-daily:{}", challenged.id);

    rate_limit::check(&key, WRONG_CODES).await??;

    let user = match two_factor.challenge(&as_typed(&input.code)).await {
        Ok(user) => user,
        Err(error) => {
            // A try that was refused for coming too soon didn't check a code.
            if error.status() == StatusCode::UNPROCESSABLE_ENTITY {
                rate_limit::hit(&key, WRONG_CODES).await?;

                // Whoever enters that many has the password: its owner is told, once.
                if let Err(refused) = rate_limit::check(&key, WRONG_CODES).await? {
                    let mail = WrongCodesEntered::held_for(refused.retry_after())?;

                    mail::to(&challenged).queue(mail).await?;
                }
            }

            return Err(error);
        }
    };

    sessions::start(&user).await
}

/// A code without the spaces it is shown with, as in `123 456`: the framework wants none.
pub fn as_typed(code: &Password) -> Password {
    code.as_str().split_whitespace().collect::<String>().into()
}

/// Sends whoever took more than ten minutes back to give their password, and says why.
fn expired() -> laravel::Result<Redirect> {
    Notice::SignInExpired.flash()?;

    Ok(redirect!(sessions::create))
}
