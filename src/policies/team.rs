use laravel::auth::{Access, policy};
use laravel::lang;

use crate::models::{Invites, Team, TeamMembership, User};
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
            Access::deny(lang::get!("Only members of the organisation can manage its teams."))
        } else {
            Access::deny_as_not_found()
        })
    }

    /// A member leaves the team of their own accord. Anyone else is removed by the organization's
    /// members.
    pub async fn remove_member(user: &User, team: &Team, membership: &TeamMembership) -> laravel::Result<Access> {
        if membership.user_id == user.id {
            return Ok(Access::allow());
        }

        Self::update(user, team).await
    }

    pub async fn delete(user: &User, team: &Team) -> laravel::Result<Access> {
        let access = Self::update(user, team).await?;

        Ok(if access.allowed() && !team.can_be_deleted().await? {
            Access::deny(lang::get!("A team that has members or repositories can't be deleted."))
        } else {
            access
        })
    }
}
