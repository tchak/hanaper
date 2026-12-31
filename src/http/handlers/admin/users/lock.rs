use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::admin::users;
use crate::http::handlers::profile::confirmation;
use crate::models::User;
use crate::policies::UserPolicy;

#[laravel::input]
#[validate(authorize(UserPolicy::lock, route))]
pub struct Lock {
    /// Told to the administrators who read the history of the account, not to its user.
    #[validate(required, max_length(5000))]
    reason: String,
}

/// Locks an account, which takes proving it is the administrator: someone who got hold of their
/// session mustn't be able to shut the users of the platform out.
pub async fn store(
    Authenticated(administrator): Authenticated<User>,
    session: Session,
    mut user: User,
    Valid(input): Valid<Lock>,
) -> laravel::Result<Redirect> {
    confirmation::require(&session)?;

    user.lock(&administrator, &input.reason).await?;

    Notice::UserLocked.flash()?;

    Ok(redirect!(users::show, &user))
}

pub async fn destroy(
    Authenticated(administrator): Authenticated<User>,
    session: Session,
    mut user: User,
) -> laravel::Result<Redirect> {
    administrator.authorize(UserPolicy::unlock, &user).await?;
    confirmation::require(&session)?;

    user.unlock(&administrator).await?;

    Notice::UserUnlocked.flash()?;

    Ok(redirect!(users::show, &user))
}
