use laravel::auth::{Access, policy};

use crate::models::{Application, User};

pub struct ApplicationPolicy;

#[policy]
impl ApplicationPolicy {
    /// An application is visible to its owners only.
    pub async fn view(user: &User, application: &Application) -> laravel::Result<Access> {
        Ok(if application.is_owned_by(user).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Owners are equals: any of them invites people to own the application with them, cancels an
    /// invitation, or removes another owner, whatever state the application is in.
    pub async fn manage_owners(user: &User, application: &Application) -> laravel::Result<Access> {
        Self::view(user, application).await
    }

    /// The members of the team an application was submitted to review it, once it is submitted.
    pub async fn review(user: &User, application: &Application) -> laravel::Result<Access> {
        let reviews = Application::query()
            .filter(Application::id.eq(application.id))
            .filter(Application::submitted_to_team_of(user))
            .exists()
            .await?;

        Ok(if reviews {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    /// An owner writes the answers of a draft.
    pub async fn write(user: &User, application: &Application) -> laravel::Result<Access> {
        let access = Self::view(user, application).await?;

        Ok(if access.allowed() && !application.can_be_submitted() {
            Access::deny("This application has been submitted: its answers can no longer be changed.")
        } else {
            access
        })
    }

    /// An owner submits a draft, as long as its repository still accepts applications.
    pub async fn submit(user: &User, application: &Application) -> laravel::Result<Access> {
        let access = Self::view(user, application).await?;

        if !access.allowed() {
            return Ok(access);
        }

        Ok(if !application.can_be_submitted() {
            Access::deny("This application has already been submitted.")
        } else if !application.repository().await?.accepts_applications() {
            Access::deny("This repository is closed and no longer accepts applications.")
        } else {
            access
        })
    }
}
