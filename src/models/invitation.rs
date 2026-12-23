use std::future::Future;

use laravel::db;
use laravel::lang;
use laravel::mail::Address;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::{Field, RuleError, ValidationRule};
use serde_json::{Value, json};

use crate::models::User;

/// How long an invitation waits for the person it was sent to.
pub const DAYS_VALID: i64 = 7;

/// How many invitations to the same organization, team or application can wait at once.
pub const MAX_WAITING: u64 = 200;

/// How long an invitation is kept once it has expired: those who can invite the person again see
/// it until then.
pub const DAYS_KEPT_EXPIRED: i64 = 30;

/// When an invitation sent now stops waiting.
pub fn expiry() -> Timestamp {
    laravel::now().plus(DAYS_VALID.days()).timestamp()
}

/// The invitations that expired before it are no longer kept.
pub fn forgotten_before() -> Timestamp {
    laravel::now().minus(DAYS_KEPT_EXPIRED.days()).timestamp()
}

/// Why a person, known by an email address, can't be invited to an organization, a team or an
/// application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    AlreadyMember,
    /// An invitation that hasn't expired is waiting for them already.
    AlreadyInvited,
    /// They declined an invitation that hasn't expired: they aren't asked again until it does.
    Declined,
    /// As many invitations are waiting as can: see `MAX_WAITING`.
    TooManyInvited,
}

impl Refusal {
    /// Says it to whoever is inviting the person to a `To`.
    pub fn message<To: Invites>(self) -> String {
        match self {
            Refusal::AlreadyMember => To::already_member(),
            Refusal::AlreadyInvited => lang::get!("This person has already been invited."),
            Refusal::Declined => lang::get!("This person declined an invitation that hasn't expired yet."),
            Refusal::TooManyInvited => To::too_many_invited(),
        }
    }
}

/// What is known of a person who can be invited, by an email address.
pub struct Prospect<I> {
    /// Whose account the address is, if it is one's.
    user: Option<User>,
    /// The invitation they were sent before, which has expired.
    expired: Option<I>,
}

/// The address to write an invitation to: in the language of its account, or in that of whoever is
/// inviting when it has none.
pub(super) fn recipient(email: &str, invitee: Option<&User>) -> Address {
    match invitee {
        Some(user) => Address::new(email).with_locale(user.locale.code()),
        None => Address::new(email),
    }
}

/// Checks that the person an address belongs to can be invited to the organization, the team or
/// the application.
pub struct Invitable<To>(pub To);

impl<To: Invites + Send> ValidationRule for Invitable<To> {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(address) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        match self.0.refusal(address).await? {
            Some(refusal) => Err(RuleError::invalid(refusal.message::<To>())),
            None => Ok(()),
        }
    }
}

/// What an organization, a team and an application have in common: people are invited to them by
/// email address, and join once they accept. Each says how it keeps its members and invitations;
/// how the two lead to one another is said here once.
#[allow(async_fn_in_trait)]
pub trait Invites: Sized + Sync {
    type Invitation: Invitation + Send;

    /// Says that the person joined it already. A whole sentence, as is the next one: how its name
    /// fits in one is up to each language.
    fn already_member() -> String;

    /// Says that as many invitations to it are waiting as can.
    fn too_many_invited() -> String;

    /// Has whoever else invites a person, or answers an invitation, wait until the transaction ends.
    async fn lock(&self) -> laravel::Result<()>;

    fn has_member(&self, user: &User) -> impl Future<Output = laravel::Result<bool>> + Send;

    /// Records the user as a member.
    async fn enrol(&self, user: &User) -> laravel::Result<()>;

    /// Records an invitation for the address.
    async fn record_invitation(&self, email: &str, inviter: &User) -> laravel::Result<()>;

    /// Tells the address that an invitation waits for it, and where to go to answer it: to sign in
    /// if it is an account's, to sign up otherwise.
    async fn send_invitation(&self, email: &str, inviter: &User, invitee: Option<&User>) -> laravel::Result<()>;

    /// The invitations sent to any of the addresses, whatever became of them.
    fn invitations_to(
        &self,
        addresses: &[String],
    ) -> impl Future<Output = laravel::Result<Vec<Self::Invitation>>> + Send;

    /// How many invitations are waiting for an answer.
    fn count_waiting(&self) -> impl Future<Output = laravel::Result<u64>> + Send;

    /// What stands in the way of inviting the person, if anything does.
    fn refusal(&self, address: &str) -> impl Future<Output = laravel::Result<Option<Refusal>>> + Send {
        async move { Ok(self.prospect(address).await?.err()) }
    }

    /// What is known of the person before they are invited, unless something stands in the way.
    fn prospect(
        &self,
        address: &str,
    ) -> impl Future<Output = laravel::Result<Result<Prospect<Self::Invitation>, Refusal>>> + Send {
        async move {
            let user = User::with_address(address).await?;

            if let Some(user) = &user
                && self.has_member(user).await?
            {
                return Ok(Err(Refusal::AlreadyMember));
            }

            let expired = match self.invitations_to(&[address.to_owned()]).await?.pop() {
                Some(invitation) if invitation.is_declined() && !invitation.is_expired() => {
                    return Ok(Err(Refusal::Declined));
                }
                Some(invitation) if !invitation.is_expired() => return Ok(Err(Refusal::AlreadyInvited)),
                expired => expired,
            };

            // Declining holds for the person, whichever of their addresses they are then invited at.
            if let Some(user) = &user {
                let theirs = self.invitations_to(&user.confirmed_addresses().await?).await?;

                if theirs.iter().any(|sent| sent.is_declined() && !sent.is_expired()) {
                    return Ok(Err(Refusal::Declined));
                }
            }

            if self.count_waiting().await? >= MAX_WAITING {
                return Ok(Err(Refusal::TooManyInvited));
            }

            Ok(Ok(Prospect { user, expired }))
        }
    }

    /// Invites the person, who joins once they accept. An invitation that expired is sent again.
    /// One whose email can't be written isn't kept; one that is kept may still fail to be queued,
    /// once the transaction has committed.
    async fn invite(&self, address: &str, inviter: &User) -> laravel::Result<Result<(), Refusal>> {
        db::transaction(async |_| {
            self.lock().await?;

            let prospect = match self.prospect(address).await? {
                Ok(prospect) => prospect,
                Err(refusal) => return Ok(Err(refusal)),
            };

            match prospect.expired {
                Some(expired) => expired.renew(inviter).await?,
                None => self.record_invitation(address, inviter).await?,
            }

            self.send_invitation(address, inviter, prospect.user.as_ref()).await?;

            Ok(Ok(()))
        })
        .await
    }

    /// Makes the user a member, as the invitation asks, and drops the other invitations that were
    /// sent to them, to any of the addresses they confirmed.
    async fn accept(&self, invitation: &Self::Invitation, user: &User) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.lock().await?;
            self.waiting(invitation).await?;

            // Somebody may have been let in by another of their addresses.
            if !self.has_member(user).await? {
                self.enrol(user).await?;
            }

            for invitation in self.invitations_to(&user.confirmed_addresses().await?).await? {
                invitation.withdraw().await?;
            }

            Ok(())
        })
        .await
    }

    /// Records that the person said no, which keeps them from being invited again until the
    /// invitation expires.
    async fn decline(&self, invitation: &Self::Invitation) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.lock().await?;
            self.waiting(invitation).await?.decline().await
        })
        .await
    }

    /// Withdraws the invitation, unless it was answered or cancelled since it was loaded: whoever
    /// cancels it is not to be told that they did when the person joined. One that was declined
    /// stays until it expires: it is what keeps the person from being invited again.
    async fn cancel(&self, invitation: &Self::Invitation) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.lock().await?;

            match self.invitations_to(&[invitation.email().to_owned()]).await?.pop() {
                Some(invitation) if invitation.is_declined() && !invitation.is_expired() => Err(laravel::abort_with(
                    409,
                    lang::get!("This person declined the invitation. It can't be removed until it expires."),
                )),
                Some(invitation) => invitation.withdraw().await,
                None => Err(laravel::abort_with(
                    409,
                    lang::get!("This invitation was answered or cancelled meanwhile."),
                )),
            }
        })
        .await
    }

    /// The invitation as it is now, as long as it still waits for an answer: it may have been
    /// cancelled or answered since it was loaded.
    async fn waiting(&self, invitation: &Self::Invitation) -> laravel::Result<Self::Invitation> {
        self.invitations_to(&[invitation.email().to_owned()])
            .await?
            .pop()
            .filter(Invitation::is_waiting)
            .ok_or_else(|| laravel::abort_with(409, lang::get!("This invitation is no longer waiting for an answer.")))
    }
}

/// An invitation to join an organization, a team or an application, sent to an email address.
#[allow(async_fn_in_trait)]
pub trait Invitation: Sized {
    fn id(&self) -> Uuid;

    fn email(&self) -> &str;

    fn expires_at(&self) -> Timestamp;

    fn declined_at(&self) -> Option<Timestamp>;

    /// Has the invitation wait again, for as long as a new one would, as if the inviter had just
    /// sent it.
    async fn renew(self, inviter: &User) -> laravel::Result<()>;

    async fn withdraw(self) -> laravel::Result<()>;

    async fn decline(self) -> laravel::Result<()>;

    fn is_expired(&self) -> bool {
        self.expires_at().is_past()
    }

    fn is_declined(&self) -> bool {
        self.declined_at().is_some()
    }

    /// What those who can invite people to the same place are told of it.
    fn for_inviters(&self) -> Value {
        json!({
            "id": self.id(),
            "email": self.email(),
            "expires_at": self.expires_at(),
            "expired": self.is_expired(),
            "declined_at": self.declined_at(),
        })
    }

    /// Whether the person it was sent to can still answer it.
    fn is_waiting(&self) -> bool {
        !self.is_expired() && !self.is_declined()
    }
}
