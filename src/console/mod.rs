use laravel::schedule::{self, Schedule};

use crate::models::UserSession;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .call(forget_idle_guests)
        .name("forget-idle-guests")
        .every_fifteen_minutes();
}

/// Deletes the sessions guests have left. Anyone can start one and leave what they typed in it, so
/// they don't last as long as those of users, which the framework deletes itself.
pub async fn forget_idle_guests() -> laravel::Result<()> {
    UserSession::query()
        .filter(UserSession::is_idle_guest())
        .delete()
        .await?;

    Ok(())
}
