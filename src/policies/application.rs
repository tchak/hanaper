use laravel::auth::{Access, policy};
use laravel::lang;

use crate::models::{Application, ApplicationHandover, HandoverCause, User};
use crate::policies::RepositoryPolicy;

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

    /// The members of the team an application is with review it, once it is submitted.
    pub async fn review(user: &User, application: &Application) -> laravel::Result<Access> {
        Ok(if application.is_reviewed_by(user).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Whoever moved an application knows of it, even once it is with a team they aren't in. Whether
    /// they can still undo it is for the handler to tell.
    pub async fn undo_move(user: &User, application: &Application) -> laravel::Result<Access> {
        let has_moved_it = application
            .handovers()
            .filter(ApplicationHandover::cause.eq(HandoverCause::Move))
            .filter(ApplicationHandover::user_id.eq(user.id))
            .exists()
            .await?;

        Ok(if has_moved_it {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Whoever can have something of theirs to write to: its owners and its reviewers. The handler
    /// tells as which of them.
    pub async fn edit(user: &User, application: &Application) -> laravel::Result<Access> {
        let access = Self::view(user, application).await?;

        match access.allowed() {
            true => Ok(access),
            false => Self::review(user, application).await,
        }
    }

    /// An owner starts another application from this one, whatever state it is in, as long as they
    /// can start one to its repository.
    pub async fn duplicate(user: &User, application: &Application) -> laravel::Result<Access> {
        let access = Self::view(user, application).await?;

        if !access.allowed() {
            return Ok(access);
        }

        let repository = application.repository().first_or_fail().await?;

        if !repository.accepts_applications() {
            return Ok(Access::deny(lang::get!(
                "This repository is closed and no longer accepts applications."
            )));
        }

        RepositoryPolicy::apply(Some(user), &repository).await
    }

    /// An owner submits a draft, as long as its repository still accepts it.
    pub async fn submit(user: &User, application: &Application) -> laravel::Result<Access> {
        let access = Self::view(user, application).await?;

        if !access.allowed() {
            return Ok(access);
        }

        Ok(if !application.can_be_submitted() {
            Access::deny(lang::get!("This application has already been submitted."))
        } else if !application.repository().first_or_fail().await?.accepts_submissions() {
            Access::deny(lang::get!(
                "This repository is closed and no longer accepts applications."
            ))
        } else {
            access
        })
    }
}
