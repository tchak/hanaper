use laravel::auth::{Access, policy};

use crate::models::{ApplicationInvitation, User};
use crate::policies::invitee;

pub struct ApplicationInvitationPolicy;

#[policy]
impl ApplicationInvitationPolicy {
    /// Accepting or declining an invitation is for the person it was sent to.
    pub async fn answer(user: &User, invitation: &ApplicationInvitation) -> laravel::Result<Access> {
        invitee(user, invitation).await
    }
}
