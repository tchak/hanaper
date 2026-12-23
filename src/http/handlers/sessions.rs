pub mod passkeys;

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{Inertia, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use crate::http::handlers::{applications, organizations, repositories, teams};
use crate::http::render_page;
use crate::models::{Organization, OrganizationInvitation, Repository, TeamInvitation, User};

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
    render_page("Sessions/Create", lang::get!("Sign in"), props! {})
}

pub async fn store(auth: Auth<User>, input: ValidRequest<Credentials>) -> laravel::Result<Redirect> {
    // What a network is allowed to get wrong about an account: a few passwords in a row, and not
    // many more by trying again every minute.
    let who = format!("{}|{}", input.email, input.request().ip_network());
    let failures = [
        (format!("signin:{who}"), Limit::per_minute(5)),
        (format!("signin-hourly:{who}"), Limit::per_hour(20)),
    ];

    for (key, limit) in &failures {
        rate_limit::check(key, *limit).await??;
    }

    let user = match auth.attempt(&input.email, &input.password).await {
        Ok(user) => user,
        Err(error) => {
            for (key, limit) in &failures {
                rate_limit::hit(key, *limit).await?;
            }

            return Err(error);
        }
    };

    for (key, _) in &failures {
        rate_limit::clear(key).await?;
    }

    start(&user).await
}

/// Sends a user who has just come in to the page they were after. Without one they start on their
/// organizations if they have any, else on their repositories if they have any, else on the
/// invitations waiting for them if there are any, else on their applications.
pub async fn start(user: &User) -> laravel::Result<Redirect> {
    Ok(if Organization::with_member(user).exists().await? {
        Redirect::intended(organizations::index, ())
    } else if Repository::with_member(user).exists().await? {
        Redirect::intended(repositories::index, ())
    } else if OrganizationInvitation::waiting_for(user).exists().await? {
        Redirect::intended(organizations::index, ())
    } else if TeamInvitation::waiting_for(user).exists().await? {
        Redirect::intended(teams::index, ())
    } else {
        Redirect::intended(applications::index, ())
    })
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(redirect!(create))
}
