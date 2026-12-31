use laravel::auth::{Access, policy};
use laravel::lang;

use crate::models::{Organization, User};
use crate::policies::manages;

pub struct OrganizationPolicy;

#[policy]
impl OrganizationPolicy {
    /// Creating an organization takes the word of an administrator of the platform.
    pub async fn create(user: &User) -> laravel::Result<Access> {
        Ok(if user.may_create_organizations() {
            Access::allow()
        } else {
            Access::deny(lang::get!("An administrator has yet to let you create organisations."))
        })
    }

    pub async fn view(user: &User, organization: &Organization) -> laravel::Result<Access> {
        Self::members_only(user, organization).await
    }

    pub async fn update(user: &User, organization: &Organization) -> laravel::Result<Access> {
        Self::members_only(user, organization).await
    }
}

impl OrganizationPolicy {
    async fn members_only(user: &User, organization: &Organization) -> laravel::Result<Access> {
        Ok(if manages(user.id, organization.id).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }
}
