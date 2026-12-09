use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Organization {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub memberships: HasMany<OrganizationMembership>,
}

impl Organization {
    pub fn with_member(user: &User) -> db::Builder<Organization> {
        Organization::query().has_where(Organization::memberships, OrganizationMembership::user_id.eq(user.id))
    }
}

#[model]
pub struct OrganizationMembership {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub user_id: Uuid,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[factory(Organization)]
pub struct OrganizationFactory;

impl OrganizationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Organization> {
        create!(Organization {
            name: fake.company(),
            description: fake.sentence(),
        })
    }

    pub fn with_member(self, user: &User) -> Self {
        self.has(
            Organization::memberships,
            OrganizationMembership::factory().for_(OrganizationMembership::user, user),
        )
    }
}

#[factory(OrganizationMembership)]
pub struct OrganizationMembershipFactory;

impl OrganizationMembershipFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<OrganizationMembership> {
        create!(OrganizationMembership {
            organization: Organization::factory(),
            user: User::factory(),
        })
    }
}
