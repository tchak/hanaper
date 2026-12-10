use laravel::db;
use laravel::model::{BelongsTo, HasMany, create, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Repository, RepositoryRevision, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationState {
    Draft,
    Submitted,
    UnderReview,
    Approved,
    Rejected,
    Dismissed,
}

/// What a user sends in answer to a repository, such as an application for a job or a grant. Not
/// to be confused with `laravel::Application`, the framework's own.
#[model]
pub struct Application {
    pub id: Uuid,
    pub repository_revision_id: Uuid,
    #[default]
    pub state: ApplicationState,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    /// The revision of the repository the application answers.
    #[belongs_to]
    pub repository_revision: BelongsTo<RepositoryRevision>,
    #[has_many]
    pub ownerships: HasMany<ApplicationOwnership>,
}

impl Application {
    /// Starts an application to the repository's active revision, owned by the user. A closed
    /// repository refuses it.
    pub async fn start(repository: &Repository, user: &User) -> laravel::Result<Application> {
        if !repository.accepts_applications() {
            return Err(laravel::abort_with(
                409,
                "This repository is closed and no longer accepts applications.",
            ));
        }

        db::transaction(async |_| {
            let revision = repository.active_revision().await?;

            let application = create!(Application {
                repository_revision: &revision
            })
            .await?;

            create!(ApplicationOwnership {
                application: &application,
                user
            })
            .await?;

            Ok(application)
        })
        .await
    }

    pub fn with_owner(user: &User) -> db::Builder<Application> {
        Application::query().has_where(Application::ownerships, ApplicationOwnership::user_id.eq(user.id))
    }
}

#[model]
pub struct ApplicationOwnership {
    pub id: Uuid,
    pub application_id: Uuid,
    pub user_id: Uuid,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
