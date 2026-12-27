//! What is deleted once it was left for long enough: the drafts nobody writes to, and the addresses
//! and the accounts nobody confirmed. `crate::console` runs it every day.

use laravel::db::{self, Condition};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};

use crate::console::Failures;
use crate::mail::DraftExpiring;
use crate::models::{
    Application, ApplicationChangeset, ApplicationOwnership, ChangesetKind, Organization, User, UserEmail, UserSession,
};

/// How long an account and an address wait to be confirmed, and a draft for one of its owners to
/// be. Asking for the link again doesn't make it any longer.
pub const DAYS_TO_CONFIRM: i64 = 7;

/// How long a draft is kept once its owners stop writing to it, when one of them confirmed their address.
pub const MONTHS_KEPT: i64 = 2;

/// How long before their draft is deleted its owners are told.
pub const DAYS_OF_NOTICE: i64 = 7;

fn days_ago(days: i64) -> Timestamp {
    laravel::now().minus(days.days()).timestamp()
}

fn drafts() -> db::Builder<ApplicationChangeset> {
    ApplicationChangeset::all_open(&[ChangesetKind::Draft])
}

pub(super) fn is_confirmed() -> Condition {
    ApplicationOwnership::user.exists_where(User::email_verified_at.is_not_null())
}

fn has_confirmed_owner() -> Condition {
    ApplicationChangeset::application.exists_where(Application::ownerships.exists_where(is_confirmed()))
}

/// The drafts nobody wrote to since their owners were told that they are about to be deleted. A write
/// leaves the application alone, as others may be under way: it is told by its date.
fn is_warned() -> Condition {
    ApplicationChangeset::application.exists_where(Application::expiry_warned_at.gt(ApplicationChangeset::updated_at))
}

/// The drafts to delete. One that has a confirmed owner is only once they had the time to do
/// something about it, however late they were told.
fn is_expired() -> Condition {
    let left_before = laravel::now().minus(MONTHS_KEPT.months()).timestamp();
    let had_notice =
        ApplicationChangeset::application.exists_where(Application::expiry_warned_at.le(days_ago(DAYS_OF_NOTICE)));
    let is_left = ApplicationChangeset::updated_at.le(left_before) & is_warned() & had_notice;
    let is_unconfirmed = ApplicationChangeset::updated_at.le(days_ago(DAYS_TO_CONFIRM)) & !has_confirmed_owner();

    is_left | is_unconfirmed
}

/// The drafts whose owners are to be told that they are about to be deleted.
fn is_expiring() -> Condition {
    let left_before = laravel::now()
        .minus(MONTHS_KEPT.months())
        .plus(DAYS_OF_NOTICE.days())
        .timestamp();

    ApplicationChangeset::updated_at.le(left_before) & !is_warned() & has_confirmed_owner()
}

/// The accounts to delete: those that never confirmed an address, and have no application.
fn is_abandoned() -> Condition {
    User::email_verified_at.is_null()
        & User::created_at.le(days_ago(DAYS_TO_CONFIRM))
        & !User::emails.exists_where(UserEmail::verified_at.is_not_null())
        & User::id.is_not_in(ApplicationOwnership::query().select_column(ApplicationOwnership::user_id))
}

/// Until when the draft of the application is kept, if nobody writes to it by then.
pub async fn expiry_of(application: &Application, draft: &ApplicationChangeset) -> laravel::Result<Timestamp> {
    let is_confirmed = application.ownerships().filter(is_confirmed()).exists().await?;

    Ok(match is_confirmed {
        true => expiry_of_confirmed(application, draft),
        false => draft
            .updated_at
            .to_zoned_datetime(TimeZone::UTC)
            .plus(DAYS_TO_CONFIRM.days())
            .timestamp(),
    })
}

fn expiry_of_confirmed(application: &Application, draft: &ApplicationChangeset) -> Timestamp {
    let left = draft
        .updated_at
        .to_zoned_datetime(TimeZone::UTC)
        .plus(MONTHS_KEPT.months())
        .timestamp();

    match application
        .expiry_warned_at
        .filter(|warned_at| *warned_at > draft.updated_at)
    {
        Some(warned_at) => left.max(
            warned_at
                .to_zoned_datetime(TimeZone::UTC)
                .plus(DAYS_OF_NOTICE.days())
                .timestamp(),
        ),
        None => left,
    }
}

/// Deletes the drafts that were left, with their answers. One that fails leaves the others to be.
pub async fn delete_expired_drafts() -> laravel::Result<()> {
    let expired = drafts()
        .filter(is_expired())
        .pluck(ApplicationChangeset::application_id)
        .await?;
    let mut failures = Failures::default();

    for id in expired {
        let deleted = db::transaction(async |_| {
            // Writes and submissions wait here, and are waited for.
            let Some(application) = Application::query()
                .filter(Application::id.eq(id))
                .lock_for_update()
                .first()
                .await?
            else {
                return Ok(());
            };
            let is_still_expired = drafts()
                .filter(ApplicationChangeset::application_id.eq(id) & is_expired())
                .exists()
                .await?;

            if !is_still_expired {
                return Ok(());
            }

            // One by one, for their tokens to lose what they picked: see `forget_application_picks`.
            for ownership in application.ownerships().get().await? {
                ownership.delete().await?;
            }

            application.delete().await
        })
        .await;

        failures.keep(deleted.with_context(|| format!("the draft `{id}` can't be deleted")));
    }

    failures.into_result()
}

/// Tells the owners of the drafts that are about to be deleted. An address nobody confirmed isn't
/// written to: it may be somebody else's. A draft that fails leaves the others to be told.
pub async fn warn_of_expiring_drafts() -> laravel::Result<()> {
    let expiring = drafts()
        .filter(is_expiring())
        .pluck(ApplicationChangeset::application_id)
        .await?;
    let mut failures = Failures::default();

    for id in expiring {
        let warned = db::transaction(async |_| {
            let Some(mut application) = Application::query()
                .filter(Application::id.eq(id))
                .lock_for_update()
                .first()
                .await?
            else {
                return Ok(());
            };
            let Some(draft) = drafts()
                .filter(ApplicationChangeset::application_id.eq(id) & is_expiring())
                .first()
                .await?
            else {
                return Ok(());
            };

            update!(application {
                expiry_warned_at: laravel::now()
            })
            .await?;

            let repository = application.repository().first_or_fail().await?;
            let organization = Organization::find_or_fail(repository.organization_id).await?;
            let owners = application
                .ownerships()
                .with(ApplicationOwnership::user)
                .filter(is_confirmed())
                .get()
                .await?;

            for ownership in &owners {
                mail::to(&ownership.user)
                    .queue(DraftExpiring::new(
                        &application,
                        &repository,
                        &organization,
                        expiry_of_confirmed(&application, &draft),
                    )?)
                    .await?;
            }

            Ok(())
        })
        .await;

        failures.keep(
            warned.with_context(|| {
                format!("the owners of the draft `{id}` can't be told that it is about to be deleted")
            }),
        );
    }

    failures.into_result()
}

/// Deletes the addresses added to an account that nobody confirmed in time.
pub async fn delete_unconfirmed_addresses() -> laravel::Result<()> {
    UserEmail::query()
        .filter(!UserEmail::is_held() & UserEmail::created_at.le(days_ago(DAYS_TO_CONFIRM)))
        .delete()
        .await?;

    Ok(())
}

/// Deletes the accounts that never confirmed an address, once they have no application left. One
/// that fails leaves the others to be.
pub async fn delete_abandoned_accounts() -> laravel::Result<()> {
    let abandoned = User::query().filter(is_abandoned()).pluck(User::id).await?;
    let mut failures = Failures::default();

    for id in abandoned {
        let deleted = db::transaction(async |_| {
            // An application that is being started waits here, and is waited for.
            User::query().filter(User::id.eq(id)).lock_for_update().first().await?;

            if let Some(user) = User::query().filter(User::id.eq(id) & is_abandoned()).first().await? {
                UserSession::query().filter(UserSession::of(&user)).delete().await?;
                user.delete().await?;
            }

            Ok(())
        })
        .await;

        failures.keep(deleted.with_context(|| format!("the account `{id}` can't be deleted")));
    }

    failures.into_result()
}
