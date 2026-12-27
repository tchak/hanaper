use laravel::schedule::{self, Schedule};

use crate::models::{
    AccessGrant, AccessToken, ApplicationInvitation, OptionSet, OrganizationInvitation, Repository, TeamInvitation,
    UserSession, closing, retention,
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
    schedule
        .call(Repository::close_due)
        .name("close-due-repositories")
        .every_minute();

    schedule
        .call(forget_idle_guests)
        .name("forget-idle-guests")
        .every_fifteen_minutes();

    schedule
        .call(forget_abandoned_imports)
        .name("forget-abandoned-imports")
        .hourly();

    schedule
        .call(forget_stale_invitations)
        .name("forget-stale-invitations")
        .daily();

    schedule
        .call(forget_expired_access_tokens)
        .name("forget-expired-access-tokens")
        .daily();

    schedule.call(forget_what_was_left).name("forget-what-was-left").daily();

    // By day, as it writes to people.
    schedule
        .call(retention::warn_of_expiring_drafts)
        .name("warn-of-expiring-drafts")
        .daily_at("08:00");
    schedule
        .call(closing::warn_draft_owners)
        .name("warn-of-closing-repositories")
        .daily_at("08:00");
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

/// Deletes the tokens that expired, and the grants they leave without any: nothing can use those
/// any more.
pub async fn forget_expired_access_tokens() -> laravel::Result<()> {
    AccessToken::query().filter(AccessToken::is_expired()).delete().await?;
    AccessGrant::query().doesnt_have(AccessGrant::tokens).delete().await?;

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
