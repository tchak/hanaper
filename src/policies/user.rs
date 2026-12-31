use laravel::auth::{Access, MustVerifyEmail, policy};
use laravel::lang;

use crate::models::User;

/// What administrators do to the accounts of the platform. To anyone else, there is nothing there.
pub struct UserPolicy;

#[policy]
impl UserPolicy {
    pub async fn view(administrator: &User, _user: &User) -> laravel::Result<Access> {
        Ok(Self::administrators_only(administrator))
    }

    /// Nobody locks themselves out: there would be nobody left to let the last administrator back in.
    pub async fn lock(administrator: &User, user: &User) -> laravel::Result<Access> {
        let access = Self::administrators_only(administrator);

        Ok(if access.allowed() && user.id == administrator.id {
            Access::deny(lang::get!("You can't lock your own account."))
        } else {
            access
        })
    }

    pub async fn unlock(administrator: &User, _user: &User) -> laravel::Result<Access> {
        Ok(Self::administrators_only(administrator))
    }

    /// Letting a user create organizations, keeping them from it, and answering their request.
    pub async fn decide_organizations(administrator: &User, _user: &User) -> laravel::Result<Access> {
        Ok(Self::administrators_only(administrator))
    }

    /// The role only goes to an account that can be used, and whose address is known to be its user's.
    pub async fn promote(administrator: &User, user: &User) -> laravel::Result<Access> {
        let access = Self::administrators_only(administrator);

        Ok(if access.allowed() && user.is_locked() {
            Access::deny(lang::get!(
                "This account is locked, so it can't administer the platform."
            ))
        } else if access.allowed() && !user.has_verified_email() {
            Access::deny(lang::get!(
                "This account has yet to confirm its email address, so it can't administer the platform."
            ))
        } else {
            access
        })
    }

    /// Nobody gives the role up themselves, so that the platform always has an administrator.
    pub async fn demote(administrator: &User, user: &User) -> laravel::Result<Access> {
        let access = Self::administrators_only(administrator);

        Ok(if access.allowed() && user.id == administrator.id {
            Access::deny(lang::get!(
                "You can't give the role up yourself. Ask another administrator to take it back."
            ))
        } else {
            access
        })
    }
}

impl UserPolicy {
    fn administrators_only(user: &User) -> Access {
        if user.is_administrator() {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}
