use laravel::event::{Event, listener};
use laravel::model::{Created, create};

use crate::events::ExampleEvent;
use crate::models::{Repository, RepositoryPath, RepositoryPathState, RepositoryRevision, User, UserEmail};

#[listener]
pub async fn handle_example(event: Event<ExampleEvent>) {
    tracing::info!(id = event.id, "Example event received");
}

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
