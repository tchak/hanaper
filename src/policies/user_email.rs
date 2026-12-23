use laravel::auth::{Access, policy};
use laravel::lang;

use crate::models::{User, UserEmail};

pub struct UserEmailPolicy;

#[policy]
impl UserEmailPolicy {
    /// Users confirm and promote their own addresses, and know nothing of anyone else's.
    pub async fn update(user: &User, email: &UserEmail) -> laravel::Result<Access> {
        Ok(if email.user_id == user.id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    pub async fn delete(user: &User, email: &UserEmail) -> laravel::Result<Access> {
        let access = Self::update(user, email).await?;

        Ok(if access.allowed() && email.is_primary_of(user) {
            Access::deny(lang::get!(
                "Make another address your primary one before removing this one."
            ))
        } else {
            access
        })
    }
}
