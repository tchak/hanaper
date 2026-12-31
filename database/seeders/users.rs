use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

/// Administers the platform.
pub const ADMINISTRATOR: &str = "administrator@example.com";
/// Manages the organisation and its repository.
pub const MANAGER: &str = "manager@example.com";
/// Reviews the applications, as a member of the repository's team.
pub const REVIEWER: &str = "reviewer@example.com";
/// Owns every application.
pub const APPLICANT: &str = "applicant@example.com";

/// One account for each side of the application, each signed in to with `password`: never in
/// production, whatever `--force` says. None has an authenticator, which nobody would have the secret
/// of: the administrator, the manager and the reviewer set theirs up on their way in.
#[seeder]
pub async fn users() -> laravel::Result<()> {
    if laravel::config().app.env.is_production() {
        return Err(laravel::Error::msg(
            "The seeds create accounts that anyone can sign in to with `password`: they are not run in production.",
        ));
    }

    create!(User::factory().creator().without_two_factor() { email: MANAGER }).await?;

    for email in [REVIEWER, APPLICANT] {
        create!(User::factory().without_two_factor() { email }).await?;
    }

    create!(User::factory().administrator().without_two_factor() { email: ADMINISTRATOR }).await?;

    Ok(())
}

pub async fn named(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}
