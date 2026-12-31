use laravel::OrAbort;
use laravel::auth::{Authenticatable, MustVerifyEmail, PersonalAccessToken, RememberToken, TwoFactorCredentials};
use laravel::crypt::Encrypted;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::lang;
use laravel::mail::Address;
use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::{
    AccountEvent, AccountEventKind, CreatorRequest, Locale, Organization, OrganizationMembership, Passkey, Team,
    UserEmail, UserSession,
};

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
    /// two-factor authentication up. A member of an organization or of a team has to have it, and so
    /// does an administrator.
    #[serde(skip)]
    pub two_factor: Option<Encrypted<TwoFactorCredentials>>,
    /// The language they read the application in, and are written to in.
    pub locale: Locale,
    /// Since when they administer the platform: its accounts, and nothing of what the accounts hold.
    #[serde(skip)]
    pub administrator_since: Option<Timestamp>,
    /// Since when the account can't be used. Whatever it has is kept, for when it is unlocked.
    #[serde(skip)]
    pub locked_at: Option<Timestamp>,
    /// Since when they may create organizations, which an administrator lets them. Joining one takes
    /// an invitation and nothing else.
    #[serde(skip)]
    pub organization_creator_since: Option<Timestamp>,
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
    /// What administrators did to the account, which is its history.
    #[has_many]
    pub account_events: HasMany<AccountEvent>,
    #[has_many]
    pub creator_requests: HasMany<CreatorRequest>,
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

    /// Whether the user administers the platform, or belongs to an organization or to a team, which
    /// they can't without two-factor authentication: they replace their authenticator, but don't go
    /// without one.
    pub async fn must_keep_two_factor(&self) -> laravel::Result<bool> {
        Ok(self.is_administrator()
            || Organization::with_member(self).exists().await?
            || Team::with_member(self).exists().await?)
    }

    pub fn is_administrator(&self) -> bool {
        self.administrator_since.is_some()
    }

    pub fn is_locked(&self) -> bool {
        self.locked_at.is_some()
    }

    /// Makes the user an administrator, on the word of another, or of whoever runs the commands of
    /// the application when there is none. Returns whether they weren't one already.
    pub async fn make_administrator(&mut self, administrator: Option<&User>) -> laravel::Result<bool> {
        db::transaction(async |_| {
            *self = self.held_by(administrator).await?;

            if self.is_administrator() {
                return Ok(false);
            }

            update!(self {
                administrator_since: laravel::now(),
            })
            .await?;
            AccountEvent::record(self, AccountEventKind::AdministratorAdded, administrator, None).await?;

            Ok(true)
        })
        .await
    }

    /// Takes the role back. Returns whether they had it.
    pub async fn remove_administrator(&mut self, administrator: &User) -> laravel::Result<bool> {
        db::transaction(async |_| {
            *self = self.held_by(Some(administrator)).await?;

            if !self.is_administrator() {
                return Ok(false);
            }

            update!(self {
                administrator_since: None::<Timestamp>,
            })
            .await?;
            AccountEvent::record(self, AccountEventKind::AdministratorRemoved, Some(administrator), None).await?;

            Ok(true)
        })
        .await
    }

    /// Locks the account, and ends what it was used through: its sessions and its access tokens.
    /// `refuse_locked` turns away whatever comes in its name from then on. Returns whether it
    /// wasn't locked already.
    pub async fn lock(&mut self, administrator: &User, reason: &str) -> laravel::Result<bool> {
        db::transaction(async |_| {
            *self = self.held_by(Some(administrator)).await?;

            if self.is_locked() {
                return Ok(false);
            }

            update!(self {
                locked_at: laravel::now(),
            })
            .await?;
            AccountEvent::record(self, AccountEventKind::Locked, Some(administrator), Some(reason)).await?;

            UserSession::query().filter(UserSession::of(self)).delete().await?;
            PersonalAccessToken::revoke_all(self).await?;

            Ok(true)
        })
        .await
    }

    /// Gives the account back to its user, who signs in again. Returns whether it was locked.
    pub async fn unlock(&mut self, administrator: &User) -> laravel::Result<bool> {
        db::transaction(async |_| {
            *self = self.held_by(Some(administrator)).await?;

            if !self.is_locked() {
                return Ok(false);
            }

            update!(self {
                locked_at: None::<Timestamp>,
            })
            .await?;
            AccountEvent::record(self, AccountEventKind::Unlocked, Some(administrator), None).await?;

            Ok(true)
        })
        .await
    }

    pub fn may_create_organizations(&self) -> bool {
        self.organization_creator_since.is_some()
    }

    /// Their request to create organizations that no administrator has answered yet: one at most.
    pub fn waiting_creator_requests(&self) -> db::Builder<CreatorRequest> {
        self.creator_requests().filter(CreatorRequest::answered_at.is_null())
    }

    /// Asks the administrators to be let create organizations. Returns whether the request was
    /// made: there is nothing to ask for a user who may already, or who has one waiting.
    pub async fn ask_to_create_organizations(&self, message: &str) -> laravel::Result<bool> {
        db::transaction(async |_| {
            let user = self.locked().await?;

            if user.may_create_organizations() || user.waiting_creator_requests().exists().await? {
                return Ok(false);
            }

            create!(CreatorRequest {
                user: &user,
                message,
                created_at: laravel::now(),
            })
            .await?;

            Ok(true)
        })
        .await
    }

    /// Lets the user create organizations, which accepts their request when they have one waiting.
    /// Returns whether they couldn't already.
    pub async fn allow_organizations(&mut self, administrator: &User) -> laravel::Result<bool> {
        db::transaction(async |_| {
            *self = self.held_by(Some(administrator)).await?;

            if self.may_create_organizations() {
                return Ok(false);
            }

            update!(self {
                organization_creator_since: laravel::now(),
            })
            .await?;
            self.answer_creator_request(administrator, None).await?;
            AccountEvent::record(self, AccountEventKind::CreatorAdded, Some(administrator), None).await?;

            Ok(true)
        })
        .await
    }

    /// Keeps the user from creating more organizations. Those they created stay as they are.
    /// Returns whether they could.
    pub async fn disallow_organizations(&mut self, administrator: &User) -> laravel::Result<bool> {
        db::transaction(async |_| {
            *self = self.held_by(Some(administrator)).await?;

            if !self.may_create_organizations() {
                return Ok(false);
            }

            update!(self {
                organization_creator_since: None::<Timestamp>,
            })
            .await?;
            AccountEvent::record(self, AccountEventKind::CreatorRemoved, Some(administrator), None).await?;

            Ok(true)
        })
        .await
    }

    /// Refuses the request of the user to create organizations, for a reason they are told. Returns
    /// whether one was waiting.
    pub async fn refuse_organizations(&mut self, administrator: &User, reason: &str) -> laravel::Result<bool> {
        db::transaction(async |_| {
            *self = self.held_by(Some(administrator)).await?;

            if !self.answer_creator_request(administrator, Some(reason)).await? {
                return Ok(false);
            }

            AccountEvent::record(
                self,
                AccountEventKind::CreatorRefused,
                Some(administrator),
                Some(reason),
            )
            .await?;

            Ok(true)
        })
        .await
    }

    /// Answers the request that waits, if any. The user is held, so no other can be made meanwhile.
    async fn answer_creator_request(&self, administrator: &User, refusal: Option<&str>) -> laravel::Result<bool> {
        let Some(mut request) = self.waiting_creator_requests().first().await? else {
            return Ok(false);
        };

        update!(request {
            answered_at: laravel::now(),
            answered_by_id: administrator.id,
            refusal,
        })
        .await?;

        Ok(true)
    }

    /// The account as it is now, locked until the transaction ends along with the administrator who
    /// changes it, who has to be one still: two who took the role from each other at once would
    /// leave nobody with it. The accounts are locked in the same order whoever asks, so neither
    /// waits for the other forever.
    async fn held_by(&self, administrator: Option<&User>) -> laravel::Result<User> {
        let ids: Vec<Uuid> = administrator.map(|user| user.id).into_iter().chain([self.id]).collect();
        let held = User::query()
            .filter(User::id.is_in(ids))
            .order_by(User::id)
            .lock_for_update()
            .get()
            .await?;

        let acts = |user: &&User| user.is_administrator() && !user.is_locked();

        if let Some(administrator) = administrator
            && !held.iter().filter(acts).any(|user| user.id == administrator.id)
        {
            return Err(laravel::abort(404));
        }

        held.into_iter().find(|user| user.id == self.id).or_abort(404)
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

    /// A user who administers the platform.
    pub fn administrator(self) -> Self {
        self.state(|user, _| user.administrator_since(laravel::now()))
    }

    /// A user an administrator let create organizations.
    pub fn creator(self) -> Self {
        self.state(|user, _| user.organization_creator_since(laravel::now()))
    }

    /// A user whose account was locked.
    pub fn locked(self) -> Self {
        self.state(|user, _| user.locked_at(laravel::now()))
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
