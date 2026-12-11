use laravel::auth::{Access, policy};

use crate::models::{Invites, Team, User};
use crate::policies::manages;

pub struct TeamPolicy;

#[policy]
impl TeamPolicy {
    /// A team is visible to its own members and to the members of its organization.
    pub async fn view(user: &User, team: &Team) -> laravel::Result<Access> {
        Ok(
            if team.has_member(user).await? || manages(user.id, team.organization_id).await? {
                Access::allow()
            } else {
                Access::deny_as_not_found()
            },
        )
    }

    /// Only the organization's members change a team's details and members.
    pub async fn update(user: &User, team: &Team) -> laravel::Result<Access> {
        if manages(user.id, team.organization_id).await? {
            return Ok(Access::allow());
        }

        Ok(if team.has_member(user).await? {
            Access::deny("Only members of the organisation can manage its teams.")
        } else {
            Access::deny_as_not_found()
        })
    }

    pub async fn delete(user: &User, team: &Team) -> laravel::Result<Access> {
        let access = Self::update(user, team).await?;

        Ok(if access.allowed() && !team.can_be_deleted().await? {
            Access::deny("A team that has members or repositories can't be deleted.")
        } else {
            access
        })
    }
}
