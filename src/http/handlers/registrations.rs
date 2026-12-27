use laravel::auth::{Auth, EmailVerification};
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules};

use crate::http::handlers::sessions;
use crate::http::{Notice, render_page};
use crate::models::{Locale, User, UserEmail};

#[laravel::input]
#[validate(anyone, rules = Self::rules)]
pub struct Registration {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required, password)]
    password: Password,
}

impl Registration {
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("email", [Rule::unique(UserEmail::email).filter(UserEmail::is_held())]))
    }
}

pub async fn create() -> Page {
    render_page("Registrations/Create", lang::get!("Create your account"), props! {})
}

pub async fn store(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(input): Valid<Registration>,
) -> laravel::Result<Redirect> {
    // The user's first address is created along with them: both or neither.
    let user = db::transaction(async |_| {
        UserEmail::release(&input.email).await?;

        create!(User {
            email: &input.email,
            password: &input.password,
            locale: Locale::current(),
        })
        .await
    })
    .await
    .map_err(UserEmail::or_taken)?;

    auth.login(&user).await?;

    verification.send_link(&user).await?;

    Notice::AccountCreated.flash()?;

    sessions::start(&user).await
}
