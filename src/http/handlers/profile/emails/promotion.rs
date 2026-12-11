use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::mail::PrimaryEmailChanged;
use crate::models::{User, UserEmail};
use crate::policies::UserEmailPolicy;

/// Makes a confirmed address the primary one: the address the user signs in with and is written
/// to. The address it replaces is told, in case the change isn't the user's.
pub async fn store(Authenticated(mut user): Authenticated<User>, email: UserEmail) -> laravel::Result<Redirect> {
    user.authorize(UserEmailPolicy::update, &email).await?;

    if !email.is_confirmed() {
        return Err(laravel::abort_with(
            409,
            "Confirm this address before making it your primary one.",
        ));
    }

    if !email.is_primary_of(&user) {
        let previous = user.email.clone();

        update!(user {
            email: &email.email,
            email_verified_at: email.verified_at,
        })
        .await?;

        mail::to(&previous).queue(PrimaryEmailChanged::new(&email)).await?;

        Notice::PrimaryEmailChanged.flash()?;
    }

    Ok(redirect!(profile::show))
}
