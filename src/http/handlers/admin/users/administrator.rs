use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::admin::users;
use crate::http::handlers::profile::confirmation;
use crate::models::User;
use crate::policies::UserPolicy;

/// Makes a user an administrator, which takes proving it is the one who does: someone who got hold
/// of their session mustn't be able to hand the platform over.
pub async fn store(
    Authenticated(administrator): Authenticated<User>,
    session: Session,
    mut user: User,
) -> laravel::Result<Redirect> {
    administrator.authorize(UserPolicy::promote, &user).await?;
    confirmation::require(&session)?;

    user.make_administrator(Some(&administrator)).await?;

    Notice::AdministratorAdded.flash()?;

    Ok(redirect!(users::show, &user))
}

pub async fn destroy(
    Authenticated(administrator): Authenticated<User>,
    session: Session,
    mut user: User,
) -> laravel::Result<Redirect> {
    administrator.authorize(UserPolicy::demote, &user).await?;
    confirmation::require(&session)?;

    user.remove_administrator(&administrator).await?;

    Notice::AdministratorRemoved.flash()?;

    Ok(redirect!(users::show, &user))
}
