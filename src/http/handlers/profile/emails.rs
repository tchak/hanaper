pub mod promotion;
pub mod verification;

use laravel::db;
use laravel::lang;
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::mail::ConfirmEmailAddress;
use crate::models::{User, UserEmail};
use crate::policies::UserEmailPolicy;

#[laravel::input]
#[validate(authenticated, rules = Self::rules)]
pub struct NewEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
}

impl NewEmail {
    /// Another account only keeps an address from being added once it holds it. The user's own is
    /// there already, confirmed or not.
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let user: User = request.user().await?.or_abort(401)?;
        let is_taken = UserEmail::is_held() | UserEmail::user_id.eq(user.id);

        Ok(rules.field("email", [Rule::unique(UserEmail::email).filter(is_taken)]))
    }
}

/// Adds an address to the account. It counts for nothing until the user confirms it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewEmail>,
) -> laravel::Result<Redirect> {
    let email = db::transaction(async |_| {
        user.locked().await?;

        if user.emails().count().await? >= UserEmail::MAX_PER_USER {
            invalid!(email => lang::get!("You can't have more than :max email addresses.", max = UserEmail::MAX_PER_USER));
        }

        UserEmail::release(&input.email).await?;

        create!(UserEmail {
            user: &user,
            email: &input.email,
        })
        .await
    })
    .await
    .map_err(UserEmail::or_taken)?;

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
