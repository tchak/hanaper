use laravel::auth::{Access, policy};

use crate::models::{Organization, User};

pub struct OrganizationPolicy;

#[policy]
impl OrganizationPolicy {
    pub async fn view(user: &User, organization: &Organization) -> laravel::Result<Access> {
        Self::members_only(user, organization).await
    }

    pub async fn update(user: &User, organization: &Organization) -> laravel::Result<Access> {
        Self::members_only(user, organization).await
    }
}

impl OrganizationPolicy {
    async fn members_only(user: &User, organization: &Organization) -> laravel::Result<Access> {
        Ok(if organization.has_member(user).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }
}
