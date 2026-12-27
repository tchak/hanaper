//! What is told of the repositories that are about to close on their own. `crate::console` tells it
//! every morning.

use laravel::db::{self, Condition};
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::console::Failures;
use crate::mail::RepositoryClosing;
use crate::models::retention::is_confirmed;
use crate::models::{
    Application, ApplicationOwnership, ApplicationState, Organization, Repository, RepositoryRevision, RepositoryState,
};

/// How long before a repository closes the owners of its drafts are told.
pub const DAYS_OF_NOTICE: i64 = 7;

/// The published repositories that close soon, and won't take the drafts they have after that.
fn is_closing_on_drafts() -> Condition {
    let now = laravel::now();

    Repository::state.eq(RepositoryState::Published)
        & Repository::accepts_drafts_once_closed.eq(false)
        & Repository::closes_at.gt(now.timestamp())
        & Repository::closes_at.le(now.plus(DAYS_OF_NOTICE.days()).timestamp())
}

/// The repository's drafts whose owners are still to be told that it closes then: they were told of
/// no closing time, or of another.
fn drafts_to_warn(repository: &Repository, closes_at: Timestamp) -> db::Builder<Application> {
    Application::query()
        .filter(Application::state.eq(ApplicationState::Draft))
        .filter(Application::repository_revision.exists_where(RepositoryRevision::repository_id.eq(repository.id)))
        .filter(Application::closing_warned_of.is_distinct_from(closes_at))
        .filter(Application::ownerships.exists_where(is_confirmed()))
}

/// Tells the owners of the drafts that can't be submitted any more once their repository closes. An
/// address nobody confirmed isn't written to: it may be somebody else's. A repository or a draft
/// that fails leaves the others to be told.
pub async fn warn_draft_owners() -> laravel::Result<()> {
    let closing = Repository::query().filter(is_closing_on_drafts()).get().await?;
    let mut failures = Failures::default();

    for repository in closing {
        let warned = warn_drafts_of(&repository, &mut failures).await;

        failures.keep(warned.with_context(|| {
            format!(
                "the drafts of the repository `{}` can't be told that it closes",
                repository.id
            )
        }));
    }

    failures.into_result()
}

async fn warn_drafts_of(repository: &Repository, failures: &mut Failures) -> laravel::Result<()> {
    let Some(closes_at) = repository.closes_at else {
        return Ok(());
    };
    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let drafts = drafts_to_warn(repository, closes_at).pluck(Application::id).await?;

    for application in drafts {
        let warned = warn_owners(application, repository, &organization, closes_at).await;

        failures.keep(warned.with_context(|| {
            format!("the owners of the draft `{application}` can't be told that its repository closes")
        }));
    }

    Ok(())
}

async fn warn_owners(
    application: Uuid,
    repository: &Repository,
    organization: &Organization,
    closes_at: Timestamp,
) -> laravel::Result<()> {
    db::transaction(async |_| {
        // A change of the closing time waits here, and is waited for. The repository is locked before
        // the application, as a submission does.
        let is_still_closing = Repository::query()
            .filter(Repository::id.eq(repository.id) & Repository::closes_at.eq(closes_at) & is_closing_on_drafts())
            .shared_lock()
            .first()
            .await?
            .is_some();
        let application = drafts_to_warn(repository, closes_at)
            .filter(Application::id.eq(application))
            .lock_for_update()
            .first()
            .await?;
        let (true, Some(mut application)) = (is_still_closing, application) else {
            return Ok(());
        };
        update!(application {
            closing_warned_of: closes_at
        })
        .await?;

        let owners = application
            .ownerships()
            .with(ApplicationOwnership::user)
            .filter(is_confirmed())
            .get()
            .await?;

        for ownership in &owners {
            mail::to(&ownership.user)
                .queue(RepositoryClosing::new(
                    &application,
                    repository,
                    organization,
                    closes_at,
                )?)
                .await?;
        }

        Ok(())
    })
    .await
}
