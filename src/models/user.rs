use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken, TwoFactorCredentials};
use laravel::crypt::Encrypted;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::lang;
use laravel::mail::Address;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{Locale, Organization, OrganizationMembership, Passkey, Team, UserEmail};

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
    /// What their authenticator and their recovery codes are checked against, once they have set
    /// two-factor authentication up. A member of an organization or of a team has to have it.
    #[serde(skip)]
    pub two_factor: Option<Encrypted<TwoFactorCredentials>>,
    /// The language they read the application in, and are written to in.
    pub locale: Locale,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub organization_memberships: HasMany<OrganizationMembership>,
    /// Every address of the account. `email` and `email_verified_at` are a copy of the primary
    /// one, which the framework signs the user in and writes to them by. A foreign key keeps
    /// `email` one of these addresses; `promote` and `UserEmail::confirm` write the copy.
    #[has_many]
    pub emails: HasMany<UserEmail>,
    #[has_many]
    pub passkeys: HasMany<Passkey>,
}

impl User {
    /// The account an address belongs to, as long as it is held: see `UserEmail::is_held`.
    pub async fn with_address(address: &str) -> laravel::Result<Option<User>> {
        User::query()
            .has_where(User::emails, UserEmail::email.eq(address) & UserEmail::is_held())
            .first()
            .await
    }

    /// The address `email` is the copy of.
    pub async fn primary_email(&self) -> laravel::Result<UserEmail> {
        self.emails().filter(UserEmail::email.eq(&self.email)).sole().await
    }

    /// Makes one of the user's confirmed addresses their primary one: the address they sign in
    /// with and are written to. Returns the address it replaces, if it is another.
    pub async fn promote(&mut self, email: &UserEmail) -> laravel::Result<Option<String>> {
        db::transaction(async |_| {
            *self = self.locked().await?;

            // The address as it is now: it may have been removed since it was loaded.
            let email = self.emails().filter(UserEmail::id.eq(email.id)).first().await?;

            let Some(email) = email else {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This address is no longer one of yours."),
                ));
            };

            if !email.is_confirmed() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Confirm this address before making it your primary one."),
                ));
            }

            if email.is_primary_of(self) {
                return Ok(None);
            }

            let previous = self.email.clone();

            update!(self {
                email: &email.email,
                email_verified_at: email.verified_at,
            })
            .await?;

            Ok(Some(previous))
        })
        .await
    }

    /// Removes one of the user's addresses, unless it is their primary one.
    pub async fn remove_email(&self, email: UserEmail) -> laravel::Result<()> {
        db::transaction(async |_| {
            // The user as they are now: the address may have become their primary one since.
            if email.is_primary_of(&self.locked().await?) {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Make another address your primary one before removing this one."),
                ));
            }

            email.delete().await
        })
        .await
    }

    /// The user as they are now, locked until the transaction ends. Changing their primary address
    /// and removing one of their addresses wait for each other here, so neither acts on what the
    /// other is changing. So does what adds and removes their views of a repository, and what adds to
    /// their addresses and passkeys: there can be only so many of each.
    pub async fn locked(&self) -> laravel::Result<User> {
        User::query()
            .filter(User::id.eq(self.id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Whether the user belongs to an organization or to a team, which they can't without two-factor
    /// authentication: they replace their authenticator, but don't go without one.
    pub async fn must_keep_two_factor(&self) -> laravel::Result<bool> {
        Ok(Organization::with_member(self).exists().await? || Team::with_member(self).exists().await?)
    }

    /// The addresses of the account that the user confirmed: another may be somebody else's.
    pub async fn confirmed_addresses(&self) -> laravel::Result<Vec<String>> {
        self.emails()
            .filter(UserEmail::verified_at.is_not_null())
            .pluck(UserEmail::email)
            .await
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_locale(user.locale.code())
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
            two_factor: TwoFactorCredentials::generate().expect("the system gives random bytes"),
            locale: Locale::default(),
        })
    }

    /// A user who signs in with their password alone, and so can't belong to an organization or a team.
    pub fn without_two_factor(self) -> Self {
        self.state(|user, _| user.two_factor(None::<TwoFactorCredentials>))
    }

    /// A user who has yet to confirm their address, and so to set two-factor authentication up.
    pub fn unverified(self) -> Self {
        self.without_two_factor()
            .state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
