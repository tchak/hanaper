use laravel::mail;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::admin::users;
use crate::mail::OrganizationsRefused;
use crate::models::User;
use crate::policies::UserPolicy;

#[laravel::input]
#[validate(authorize(UserPolicy::decide_organizations, route))]
pub struct Refusal {
    /// Told to the user, who may ask again.
    #[validate(required, max_length(2000))]
    reason: String,
}

/// Refuses the request of a user to create organizations, and tells them why. Accepting it is
/// letting them, in `creator::store`.
pub async fn destroy(
    Authenticated(administrator): Authenticated<User>,
    mut user: User,
    Valid(input): Valid<Refusal>,
) -> laravel::Result<Redirect> {
    if user.refuse_organizations(&administrator, &input.reason).await? {
        mail::to(&user).queue(OrganizationsRefused::new(input.reason)?).await?;
        Notice::CreatorRequestRefused.flash()?;
    }

    Ok(redirect!(users::show, &user))
}
