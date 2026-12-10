use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::applications;
use crate::models::{Application, User};
use crate::policies::ApplicationPolicy;

pub async fn store(user: Authenticated<User>, mut application: Application) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::submit, &application).await?;

    application.submit(&user).await?;

    Notice::ApplicationSubmitted.flash()?;

    Ok(redirect!(applications::show, &application))
}
