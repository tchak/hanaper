use laravel::event::{Event, listener};
use laravel::model::{Created, create};

use crate::events::ExampleEvent;
use crate::models::{Repository, RepositoryRevision};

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
