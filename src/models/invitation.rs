use std::future::Future;

use laravel::db;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::{Field, RuleError, ValidationRule};

use crate::models::{User, UserEmail};

/// How long an invitation waits for the person it was sent to.
pub const DAYS_VALID: i64 = 7;

/// How many invitations to the same organization, or to the same team, can wait at once.
pub const MAX_WAITING: u64 = 200;

/// When an invitation sent now stops waiting.
pub fn expiry() -> Timestamp {
    laravel::now().plus(DAYS_VALID.days()).timestamp()
}

/// What came of adding a person, known by an email address, to an organization or a team.
pub enum Welcome {
    /// Their address is confirmed, so they are a member from now on.
    Added,
    /// They were sent an invitation, which waits for them to confirm their address.
    Invited,
    /// Nothing came of it.
    Refused(Refusal),
}

/// Why a person, known by an email address, can't be added to an organization or a team.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    AlreadyMember,
    /// An invitation that hasn't expired is waiting for them already.
    AlreadyInvited,
    /// As many invitations are waiting as can: see `MAX_WAITING`.
    TooManyInvited,
}

impl Refusal {
    /// Says it to whoever is adding the person to a `To`.
    pub fn message<To: Invites>(self) -> String {
        match self {
            Refusal::AlreadyMember => format!("This person is already a member of the {}.", To::NOUN),
            Refusal::AlreadyInvited => "This person has already been invited.".to_owned(),
            Refusal::TooManyInvited => format!(
                "Too many invitations to the {} are waiting for an answer. Cancel some, or wait for them to expire.",
                To::NOUN
            ),
        }
    }
}

/// Checks that the person an address belongs to can be added to the organization or the team.
pub struct Addable<To>(pub To);

impl<To: Invites + Send> ValidationRule for Addable<To> {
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

/// What an organization and a team have in common: people join them by email address. Each says
/// how it keeps its members and invitations; how the two lead to one another is said here once.
#[allow(async_fn_in_trait)]
pub trait Invites: Sized + Sync {
    type Invitation: Invitation<To = Self> + Send;

    /// What it is called in a sentence.
    const NOUN: &str;

    /// Has whoever else adds a person wait until the transaction ends.
    async fn lock(&self) -> laravel::Result<()>;

    fn has_member(&self, user: &User) -> impl Future<Output = laravel::Result<bool>> + Send;

    /// Records the user as a member, and tells them by email.
    async fn enrol(&self, user: &User) -> laravel::Result<()>;

    /// Records an invitation for the address.
    async fn invite(&self, email: &str) -> laravel::Result<()>;

    /// Tells the address that an invitation waits for it, and where to go: to sign in if it is an
    /// account's, to sign up otherwise.
    async fn send_invitation(&self, email: &str, registered: bool) -> laravel::Result<()>;

    /// The invitations sent to any of the addresses, expired or not.
    fn invitations_to(
        &self,
        addresses: &[String],
    ) -> impl Future<Output = laravel::Result<Vec<Self::Invitation>>> + Send;

    /// How many invitations haven't expired.
    fn count_waiting(&self) -> impl Future<Output = laravel::Result<u64>> + Send;

    /// What stands in the way of adding the person, if anything does.
    fn refusal(&self, address: &str) -> impl Future<Output = laravel::Result<Option<Refusal>>> + Send {
        async move {
            if let Some((user, email)) = User::with_address(address).await? {
                if self.has_member(&user).await? {
                    return Ok(Some(Refusal::AlreadyMember));
                }

                // They join straight away: no invitation counts.
                if email.is_confirmed() {
                    return Ok(None);
                }
            }

            let invitations = self.invitations_to(&[address.to_owned()]).await?;

            if invitations.iter().any(|invitation| !invitation.is_expired()) {
                return Ok(Some(Refusal::AlreadyInvited));
            }

            Ok((self.count_waiting().await? >= MAX_WAITING).then_some(Refusal::TooManyInvited))
        }
    }

    /// Adds the person straight away when their address is confirmed, and invites them otherwise.
    /// An invitation that expired is sent again. One whose email can't be written isn't kept; one
    /// that is kept may still fail to be queued, once the transaction has committed.
    async fn welcome(&self, address: &str) -> laravel::Result<Welcome> {
        db::transaction(async |_| {
            // A confirmation of the address that is under way finishes first: it looks for the
            // invitations to accept before this one would be made, so the person is added instead.
            UserEmail::query()
                .filter(UserEmail::email.eq(address))
                .shared_lock()
                .first()
                .await?;
            self.lock().await?;

            if let Some(refusal) = self.refusal(address).await? {
                return Ok(Welcome::Refused(refusal));
            }

            let user = User::with_address(address).await?;

            if let Some((user, email)) = &user
                && email.is_confirmed()
            {
                self.add_member(user).await?;

                return Ok(Welcome::Added);
            }

            match self.invitations_to(&[address.to_owned()]).await?.pop() {
                Some(expired) => expired.renew().await?,
                None => self.invite(address).await?,
            }

            self.send_invitation(address, user.is_some()).await?;

            Ok(Welcome::Invited)
        })
        .await
    }

    /// Makes the user a member, tells them by email, and drops the invitations that led here, if any.
    async fn add_member(&self, user: &User) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.enrol(user).await?;

            for invitation in self.invitations_to(&user.addresses().await?).await? {
                invitation.withdraw().await?;
            }

            Ok(())
        })
        .await
    }
}

/// An invitation to join an organization or a team, sent to an email address.
#[allow(async_fn_in_trait)]
pub trait Invitation: Sized {
    type To: Invites<Invitation = Self>;

    /// What the invitation is to. It has to be loaded: `pending_for` does.
    fn to(&self) -> &Self::To;

    fn expires_at(&self) -> Timestamp;

    /// Has the invitation wait again, for as long as a new one would.
    async fn renew(self) -> laravel::Result<()>;

    async fn withdraw(self) -> laravel::Result<()>;

    /// The invitations sent to any of the addresses that haven't expired, with what they are to,
    /// in the order of what they are to: what accepts them locks it in that order.
    async fn pending_for(addresses: Vec<String>) -> laravel::Result<Vec<Self>>;

    fn is_expired(&self) -> bool {
        self.expires_at().is_past()
    }

    /// Turns every invitation that hasn't expired, and was sent to an address the user has
    /// confirmed, into a membership.
    async fn accept_all(user: &User) -> laravel::Result<()> {
        db::transaction(async |_| {
            for invitation in Self::pending_for(user.confirmed_addresses().await?).await? {
                // Whatever else adds the user meanwhile, such as confirming another of their
                // addresses, goes first.
                invitation.to().lock().await?;

                if invitation.to().has_member(user).await? {
                    invitation.withdraw().await?;
                } else {
                    // Which drops the invitation, and any other that was sent to the user.
                    invitation.to().add_member(user).await?;
                }
            }

            Ok(())
        })
        .await
    }
}
