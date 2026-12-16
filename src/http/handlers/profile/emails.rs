pub mod promotion;
pub mod verification;

use laravel::db;
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::mail::ConfirmEmailAddress;
use crate::models::{User, UserEmail};
use crate::policies::UserEmailPolicy;

#[laravel::input]
#[validate(authenticated)]
pub struct NewEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(UserEmail::email))]
    email: String,
}

/// Adds an address to the account. It counts for nothing until the user confirms it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewEmail>,
) -> laravel::Result<Redirect> {
    let email = db::transaction(async |_| {
        user.locked().await?;

        if user.emails().count().await? >= UserEmail::MAX_PER_USER {
            invalid!(email => format!("You can't have more than {} email addresses.", UserEmail::MAX_PER_USER));
        }

        create!(UserEmail {
            user: &user,
            email: &input.email,
        })
        .await
    })
    .await?;

    mail::to(&email.email).queue(ConfirmEmailAddress::new(&email)?).await?;

    Notice::EmailAdded.flash()?;

    Ok(redirect!(profile::show))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, email: UserEmail) -> laravel::Result<Redirect> {
    user.authorize(UserEmailPolicy::delete, &email).await?;

    user.remove_email(email).await?;

    Notice::EmailRemoved.flash()?;

    Ok(redirect!(profile::show))
}
