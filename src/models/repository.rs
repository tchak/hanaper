use laravel::db;
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{Organization, Team, TeamMembership, User};

/// A repository starts as a draft, is published, and then goes back and forth between closed and
/// published as it is closed and reopened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryState {
    Draft,
    Published,
    Closed,
}

#[model]
pub struct Repository {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub state: RepositoryState,
    /// When the repository was last published or reopened.
    pub published_at: Option<Timestamp>,
    /// When the repository was last closed. Kept once it is reopened.
    pub closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to_many]
    pub teams: BelongsToMany<Team>,
}

impl Repository {
    /// The repositories assigned to at least one of the user's teams.
    pub fn with_member(user: &User) -> db::Builder<Repository> {
        Repository::query().has_where(
            Repository::teams,
            Team::memberships.exists_where(TeamMembership::user_id.eq(user.id)),
        )
    }

    pub async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        Repository::with_member(user)
            .filter(Repository::id.eq(self.id))
            .exists()
            .await
    }

    /// Publishing covers both a draft's first publication and the reopening of a closed repository.
    pub fn can_be_published(&self) -> bool {
        matches!(self.state, RepositoryState::Draft | RepositoryState::Closed)
    }

    pub fn can_be_closed(&self) -> bool {
        self.state == RepositoryState::Published
    }

    pub fn can_be_deleted(&self) -> bool {
        self.state != RepositoryState::Published
    }

    /// Whether the user belongs to the organization the repository is part of, which is what lets them manage it.
    pub async fn is_managed_by(&self, user: &User) -> laravel::Result<bool> {
        Organization::with_member(user)
            .filter(Organization::id.eq(self.organization_id))
            .exists()
            .await
    }
}

#[factory(Repository)]
pub struct RepositoryFactory;

impl RepositoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Repository> {
        create!(Repository {
            organization: Organization::factory(),
            name: fake.company(),
            description: fake.sentence(),
        })
    }

    pub fn published(self) -> Self {
        self.state(|repository, _| {
            repository
                .state(RepositoryState::Published)
                .published_at(laravel::now())
        })
    }

    pub fn closed(self) -> Self {
        self.state(|repository, _| {
            repository
                .state(RepositoryState::Closed)
                .published_at(laravel::now().minus(1.day()))
                .closed_at(laravel::now())
        })
    }
}
