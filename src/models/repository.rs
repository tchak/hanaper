use laravel::db;
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Organization, Team, TeamMembership, User};

#[model]
pub struct Repository {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub description: Option<String>,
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
}
