use laravel::db::seeder;

mod community_fund;
mod users;

pub use community_fund::community_fund;
pub use users::users;

// With its events: a user's first address is created by a listener, and they can't be without it.
#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    users().await?;
    community_fund().await?;

    Ok(())
}
