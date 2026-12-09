use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::http::handlers::{organizations, teams};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Credentials {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("Sessions/Create", props! {})
}

pub async fn store(auth: Auth<User>, input: ValidRequest<Credentials>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("signin:{}|{}", input.email, input.request().ip());

    rate_limit::check(&key, limit).await??;

    let user = match auth.attempt(&input.email, &input.password).await {
        Ok(user) => user,
        Err(error) => {
            rate_limit::hit(&key, limit).await?;

            return Err(error);
        }
    };

    rate_limit::clear(&key).await?;

    start(&user).await
}

/// Sends a user who has just come in to the page they were after, or else to their teams when
/// that is all they have, and to their organizations otherwise.
pub async fn start(user: &User) -> laravel::Result<Redirect> {
    Ok(if user.belongs_only_to_teams().await? {
        Redirect::intended(teams::index, ())
    } else {
        Redirect::intended(organizations::index, ())
    })
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(redirect!(create))
}
