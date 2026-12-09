use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::organizations;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Registration {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("Registrations/Create", props! {})
}

pub async fn store(auth: Auth<User>, Valid(input): Valid<Registration>) -> laravel::Result<Redirect> {
    let user = create!(User {
        email: &input.email,
        password: &input.password,
    })
    .await?;

    auth.login(&user).await?;

    Ok(redirect!(organizations::index))
}
