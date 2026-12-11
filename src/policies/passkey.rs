use laravel::auth::{Access, policy};

use crate::models::{Passkey, User};

pub struct PasskeyPolicy;

#[policy]
impl PasskeyPolicy {
    /// Users remove their own passkeys, and know nothing of anyone else's.
    pub async fn delete(user: &User, passkey: &Passkey) -> laravel::Result<Access> {
        Ok(if passkey.user_id == user.id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }
}
