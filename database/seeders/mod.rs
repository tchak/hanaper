use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

// With its events: a user's first address is created by a listener, and they can't be without it.
#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    // User::factory().count(10).create().await?;

    create!(User::factory() {
        email: "test@example.com",
    })
    .await?;

    Ok(())
}
