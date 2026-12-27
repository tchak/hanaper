use laravel::event::{Event, listener};
use laravel::mail;
use laravel::model::{Created, Deleted, create};

use crate::mail::ApplicationTransitioned;
use crate::models::{
    AccessGrant, ApplicationOwnership, ApplicationState, ApplicationTransition, GrantKind, Organization,
    OrganizationMembership, Repository, RepositoryPath, RepositoryPathState, RepositoryRevision, TeamMembership, User,
    UserEmail,
};

/// A repository is born with a draft revision, wherever it is created. Running at dispatch keeps
/// the two in the same transaction.
#[listener(at_dispatch)]
pub async fn create_draft_revision(event: Event<Created<Repository>>) -> laravel::Result<()> {
    create!(RepositoryRevision {
        repository: &event.model
    })
    .await?;

    Ok(())
}

/// A repository is born with a draft path too. Its id stands in until it is given the slug chosen
/// for it, as no other repository can have taken that.
#[listener(at_dispatch)]
pub async fn create_draft_path(event: Event<Created<Repository>>) -> laravel::Result<()> {
    let repository = &event.model;

    create!(RepositoryPath {
        organization_id: repository.organization_id,
        repository,
        slug: repository.id.to_string(),
        state: RepositoryPathState::Draft,
    })
    .await?;

    Ok(())
}

/// The address a user is created with is their first, and so their primary one. Running at
/// dispatch keeps the two in the same transaction.
#[listener(at_dispatch)]
pub async fn create_primary_email(event: Event<Created<User>>) -> laravel::Result<()> {
    let user = &event.model;

    create!(UserEmail {
        user,
        email: &user.email,
        verified_at: user.email_verified_at,
    })
    .await?;

    Ok(())
}

/// Every owner of an application hears of each change of its state, from a worker. Each email is
/// queued on its own, so a failed delivery is retried without sending the others again. Only when
/// this fails in between may its next try write again to those it had come to. That a review started
/// by itself goes untold: the email about the submission, made at the same time, says what it means.
#[listener(queued, tries = 3, backoff = 1.minutes())]
pub async fn notify_application_owners(event: Event<Created<ApplicationTransition>>) -> laravel::Result<()> {
    let transition = &event.model;

    if transition.is_automatic() && transition.to_state == ApplicationState::UnderReview {
        return Ok(());
    }

    let application = transition.application().first_or_fail().await?;
    let can_be_corrected = !application.went_on_to(ApplicationState::UnderReview).await?;
    let repository = application.repository().first_or_fail().await?;
    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let submitted_by = match transition.from_state {
        ApplicationState::Draft => transition.user().first().await?,
        _ => None,
    };

    let owners = application.ownerships().with(ApplicationOwnership::user).get().await?;

    for ownership in &owners {
        mail::to(&ownership.user)
            .queue(ApplicationTransitioned::new(
                transition,
                &application,
                &repository,
                &organization,
                submitted_by.as_ref(),
                can_be_corrected,
            )?)
            .await?;
    }

    Ok(())
}

/// A token reaches what it picked for as long as its user does. Whoever leaves an organization
/// loses what their tokens picked of it, wherever they are removed from it. Running at dispatch
/// keeps the two in the same transaction.
#[listener(at_dispatch)]
pub async fn forget_organization_picks(event: Event<Deleted<OrganizationMembership>>) -> laravel::Result<()> {
    let user = User::find_or_fail(event.model.user_id).await?;

    AccessGrant::forget_unreached(&user, GrantKind::Organizations).await
}

/// Whoever leaves a team loses what their tokens picked of it, and of the repositories they
/// reviewed with it alone.
#[listener(at_dispatch)]
pub async fn forget_team_picks(event: Event<Deleted<TeamMembership>>) -> laravel::Result<()> {
    let user = User::find_or_fail(event.model.user_id).await?;

    AccessGrant::forget_unreached(&user, GrantKind::Teams).await
}

/// Whoever stops owning an application loses what their tokens picked of it, and of its
/// repository when they have no other application on it.
#[listener(at_dispatch)]
pub async fn forget_application_picks(event: Event<Deleted<ApplicationOwnership>>) -> laravel::Result<()> {
    let user = User::find_or_fail(event.model.user_id).await?;

    AccessGrant::forget_unreached(&user, GrantKind::Applications).await
}
