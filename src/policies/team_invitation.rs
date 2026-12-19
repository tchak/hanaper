use laravel::auth::{Access, policy};

use crate::models::{TeamInvitation, User};
use crate::policies::invitee;

pub struct TeamInvitationPolicy;

#[policy]
impl TeamInvitationPolicy {
    /// Accepting or declining an invitation is for the person it was sent to.
    pub async fn answer(user: &User, invitation: &TeamInvitation) -> laravel::Result<Access> {
        invitee(user, invitation).await
    }
}
