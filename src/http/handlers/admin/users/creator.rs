use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::admin::users;
use crate::mail::OrganizationsAllowed;
use crate::models::User;
use crate::policies::UserPolicy;

/// Lets a user create organizations, be it on their request or without one, and tells them.
pub async fn store(Authenticated(administrator): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    administrator.authorize(UserPolicy::decide_organizations, &user).await?;

    if user.allow_organizations(&administrator).await? {
        mail::to(&user).queue(OrganizationsAllowed::new()?).await?;
    }

    Notice::CreatorAdded.flash()?;

    Ok(redirect!(users::show, &user))
}

pub async fn destroy(Authenticated(administrator): Authenticated<User>, mut user: User) -> laravel::Result<Redirect> {
    administrator.authorize(UserPolicy::decide_organizations, &user).await?;

    user.disallow_organizations(&administrator).await?;

    Notice::CreatorRemoved.flash()?;

    Ok(redirect!(users::show, &user))
}
