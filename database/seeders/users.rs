use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

/// Manages the organisation and its repository.
pub const MANAGER: &str = "manager@example.com";
/// Reviews the applications, as a member of the repository's team.
pub const REVIEWER: &str = "reviewer@example.com";
/// Owns every application.
pub const APPLICANT: &str = "applicant@example.com";

/// One account for each side of the application, each signed in to with `password`.
#[seeder]
pub async fn users() -> laravel::Result<()> {
    for email in [MANAGER, REVIEWER, APPLICANT] {
        create!(User::factory() { email }).await?;
    }

    Ok(())
}

pub async fn named(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}
