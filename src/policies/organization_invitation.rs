use laravel::auth::{Access, policy};

use crate::models::{OrganizationInvitation, User};
use crate::policies::invitee;

pub struct OrganizationInvitationPolicy;

#[policy]
impl OrganizationInvitationPolicy {
    /// Accepting or declining an invitation is for the person it was sent to.
    pub async fn answer(user: &User, invitation: &OrganizationInvitation) -> laravel::Result<Access> {
        invitee(user, invitation).await
    }
}
