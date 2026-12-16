use laravel::db;
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};

use crate::models::User;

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
    AlreadyMember,
    /// An invitation that hasn't expired is waiting for them already.
    AlreadyInvited,
    /// As many invitations are waiting as can: see `MAX_WAITING`.
    TooManyInvited,
}

/// What an organization and a team have in common: people join them by email address. Each says
/// how it keeps its members and invitations; how the two lead to one another is said here once.
#[allow(async_fn_in_trait)]
pub trait Invites: Sized {
    type Invitation: Invitation<To = Self>;

    /// Has whoever else adds a person wait until the transaction ends.
    async fn lock(&self) -> laravel::Result<()>;

    async fn has_member(&self, user: &User) -> laravel::Result<bool>;

    /// Records the user as a member, and tells them by email.
    async fn enrol(&self, user: &User) -> laravel::Result<()>;

    /// Records an invitation for the address.
    async fn invite(&self, email: &str) -> laravel::Result<()>;

    /// Tells the address that an invitation waits for it, and where to go: to sign in if it is an
    /// account's, to sign up otherwise.
    async fn send_invitation(&self, email: &str, registered: bool) -> laravel::Result<()>;

    /// The invitations sent to any of the addresses, expired or not.
    async fn invitations_to(&self, addresses: &[String]) -> laravel::Result<Vec<Self::Invitation>>;

    /// How many invitations haven't expired.
    async fn count_waiting(&self) -> laravel::Result<u64>;

    /// Adds the person straight away when their address is confirmed, and invites them otherwise.
    /// An invitation that expired is sent again. One that can't be sent isn't kept.
    async fn welcome(&self, address: &str) -> laravel::Result<Welcome> {
        db::transaction(async |_| {
            self.lock().await?;

            let user = User::with_address(address).await?;

            if let Some((user, email)) = &user {
                if self.has_member(user).await? {
                    return Ok(Welcome::AlreadyMember);
                }

                if email.is_confirmed() {
                    self.add_member(user).await?;

                    return Ok(Welcome::Added);
                }
            }

            let invitation = self.invitations_to(&[address.to_owned()]).await?.pop();

            if invitation.as_ref().is_some_and(|invitation| !invitation.is_expired()) {
                return Ok(Welcome::AlreadyInvited);
            }

            if self.count_waiting().await? >= MAX_WAITING {
                return Ok(Welcome::TooManyInvited);
            }

            match invitation {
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

    /// The invitations sent to any of the addresses that haven't expired, with what they are to.
    async fn pending_for(addresses: Vec<String>) -> laravel::Result<Vec<Self>>;

    fn is_expired(&self) -> bool {
        self.expires_at().is_past()
    }

    /// Turns every invitation that hasn't expired, and was sent to an address the user has
    /// confirmed, into a membership.
    async fn accept_all(user: &User) -> laravel::Result<()> {
        for invitation in Self::pending_for(user.confirmed_addresses().await?).await? {
            if invitation.to().has_member(user).await? {
                invitation.withdraw().await?;
            } else {
                // Which drops the invitation, and any other that was sent to the user.
                invitation.to().add_member(user).await?;
            }
        }

        Ok(())
    }
}
