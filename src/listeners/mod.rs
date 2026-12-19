use laravel::event::{Event, listener};
use laravel::mail;
use laravel::model::{Created, create};

use crate::mail::ApplicationTransitioned;
use crate::models::{
    ApplicationOwnership, ApplicationState, ApplicationTransition, Organization, Repository, RepositoryPath,
    RepositoryPathState, RepositoryRevision, User, UserEmail,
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
/// queued on its own, so a failed delivery is retried without sending the others again.
#[listener(queued)]
pub async fn notify_application_owners(event: Event<Created<ApplicationTransition>>) -> laravel::Result<()> {
    let transition = &event.model;
    let application = transition.application().first_or_fail().await?;
    let repository = application.repository().await?;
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
            )?)
            .await?;
    }

    Ok(())
}
