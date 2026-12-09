use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Organization, OrganizationMembership, Team};

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub organization_memberships: HasMany<OrganizationMembership>,
}

impl User {
    /// Whether teams are all the user has: at least one of them, and no organization.
    pub async fn belongs_only_to_teams(&self) -> laravel::Result<bool> {
        if Organization::with_member(self).exists().await? {
            return Ok(false);
        }

        Team::with_member(self).exists().await
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
