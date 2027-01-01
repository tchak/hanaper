pub mod administrators;

use laravel::schedule::{self, Schedule};

use crate::models::{
    ApplicationInvitation, OptionSet, OrganizationInvitation, Repository, TeamInvitation, UserSession, closing,
    retention,
};

/// What went wrong in a task that goes through things one at a time, and goes on with the others
/// when one fails: none that fails each time keeps the rest from being done. The first error fails
/// the task once it is through, and the next ones are reported as they come.
#[derive(Default)]
pub struct Failures(Option<laravel::Error>);

impl Failures {
    pub fn keep(&mut self, done: laravel::Result<()>) {
        match (done, &self.0) {
            (Ok(()), _) => {}
            (Err(error), None) => self.0 = Some(error),
            (Err(error), Some(_)) => laravel::report(error),
        }
    }

    pub fn into_result(self) -> laravel::Result<()> {
        self.0.map_or(Ok(()), Err)
    }
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // Each instance of the application runs the schedule: only one of them does each task.
    // None is due more than once an hour, as each time wakes the application up on Laravel Cloud.

    // A repository takes no applications from its closing time on, however late this is.
    schedule
        .call(Repository::close_due)
        .name("close-due-repositories")
        .hourly()
        .on_one_runner();

    schedule
        .call(forget_idle_guests)
        .name("forget-idle-guests")
        .hourly()
        .on_one_runner();

    schedule
        .call(forget_abandoned_imports)
        .name("forget-abandoned-imports")
        .hourly()
        .on_one_runner();

    schedule
        .call(forget_stale_invitations)
        .name("forget-stale-invitations")
        .daily()
        .on_one_runner();

    // What a token was granted goes with it.
    schedule.command("auth:prune-tokens").daily().on_one_runner();

    schedule
        .call(forget_what_was_left)
        .name("forget-what-was-left")
        .daily()
        .on_one_runner();

    // By day, as it writes to people.
    schedule
        .call(retention::warn_of_expiring_drafts)
        .name("warn-of-expiring-drafts")
        .daily_at("08:00")
        .on_one_runner();
    schedule
        .call(closing::warn_draft_owners)
        .name("warn-of-closing-repositories")
        .daily_at("08:00")
        .on_one_runner();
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

/// Deletes the lists of options that were imported for a choice that never took them.
pub async fn forget_abandoned_imports() -> laravel::Result<()> {
    OptionSet::query().filter(OptionSet::is_abandoned()).delete().await?;

    Ok(())
}

/// Deletes the invitations that expired long ago, which nobody answers any more and which would
/// otherwise be listed for good.
pub async fn forget_stale_invitations() -> laravel::Result<()> {
    OrganizationInvitation::query()
        .filter(OrganizationInvitation::is_stale())
        .delete()
        .await?;
    TeamInvitation::query()
        .filter(TeamInvitation::is_stale())
        .delete()
        .await?;
    ApplicationInvitation::query()
        .filter(ApplicationInvitation::is_stale())
        .delete()
        .await?;

    Ok(())
}

/// Deletes the drafts nobody writes to any more, then the addresses and the accounts nobody
/// confirmed: an account goes with the last of its drafts. Each is done whatever became of the one
/// before it.
pub async fn forget_what_was_left() -> laravel::Result<()> {
    let mut failures = Failures::default();

    failures.keep(retention::delete_expired_drafts().await);
    failures.keep(retention::delete_unconfirmed_addresses().await);
    failures.keep(retention::delete_abandoned_accounts().await);

    failures.into_result()
}
