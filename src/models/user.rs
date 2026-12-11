use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{OrganizationMembership, Passkey, UserEmail};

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
    /// Every address of the account. `email` is the copy of the primary one.
    #[has_many]
    pub emails: HasMany<UserEmail>,
    #[has_many]
    pub passkeys: HasMany<Passkey>,
}

impl User {
    /// The account an address belongs to, with what is known of that address.
    pub async fn with_address(address: &str) -> laravel::Result<Option<(User, UserEmail)>> {
        let Some(email) = UserEmail::first_where(UserEmail::email.eq(address)).await? else {
            return Ok(None);
        };
        let user = User::find_or_fail(email.user_id).await?;

        Ok(Some((user, email)))
    }

    /// The addresses of the account, confirmed or not.
    pub async fn addresses(&self) -> laravel::Result<Vec<String>> {
        self.emails().pluck(UserEmail::email).await
    }

    pub async fn confirmed_addresses(&self) -> laravel::Result<Vec<String>> {
        self.emails()
            .filter(UserEmail::verified_at.is_not_null())
            .pluck(UserEmail::email)
            .await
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
