use laravel::auth::{Access, policy};

use crate::models::{AccessGrant, User};

pub struct AccessGrantPolicy;

#[policy]
impl AccessGrantPolicy {
    /// Users revoke their own tokens, and know nothing of anyone else's.
    pub async fn delete(user: &User, grant: &AccessGrant) -> laravel::Result<Access> {
        Ok(if grant.user_id == user.id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }
}
