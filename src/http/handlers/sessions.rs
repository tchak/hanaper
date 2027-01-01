pub mod passkeys;
pub mod two_factor;

use laravel::auth::{Auth, TwoFactorRequired};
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

/// Whoever is led here may have had a session that ended elsewhere, as when their account was locked
/// or their password changed: the Back button shows nothing of what it had open.
#[laravel::auth::page(login)]
pub async fn create() -> Page {
    render_page("Sessions/Create", lang::get!("Sign in"), props! {}).clear_history()
}

pub async fn store(auth: Auth<User>, input: ValidRequest<Credentials>) -> laravel::Result<Redirect> {
    // `attempt` allows a network a few wrong passwords in a row about an account. This keeps it from
    // getting many more by trying again every minute.
    let key = format!("signin-hourly:{}|{}", input.email, input.request().ip_network());
    let limit = Limit::per_hour(20);

    rate_limit::check(&key, limit).await??;

    let user = match auth.attempt(&input.email, &input.password).await {
        Ok(user) => user,
        // The password was the right one: the code is asked for next, and has a limit of its own.
        Err(error) if error.is::<TwoFactorRequired>() => {
            rate_limit::clear(&key).await?;

            return Err(error);
        }
        Err(error) => {
            // A try that was refused for coming too soon didn't check a password.
            if error.status() != StatusCode::TOO_MANY_REQUESTS {
                rate_limit::hit(&key, limit).await?;
            }

            return Err(error);
        }
    };

    rate_limit::clear(&key).await?;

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
