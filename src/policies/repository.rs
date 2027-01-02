use laravel::auth::{Access, policy};
use laravel::lang;

use crate::models::{Repository, RepositoryState, User};
use crate::policies::manages;

pub struct RepositoryPolicy;

#[policy]
impl RepositoryPolicy {
    /// The members of a repository's teams review the applications submitted to it.
    pub async fn view(user: &User, repository: &Repository) -> laravel::Result<Access> {
        if repository.has_member(user).await? {
            return Ok(Access::allow());
        }

        Ok(if manages(user.id, repository.organization_id).await? {
            Access::deny(lang::get!(
                "Only members of the teams assigned to this repository can review its applications."
            ))
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Anyone applies to a repository that has been published. A draft is for its own people to
    /// try out: the members of its organization and of its teams. To anyone else, it isn't there yet.
    /// A guest sees what there is to apply to, and signs in to start.
    pub async fn apply(user: Option<&User>, repository: &Repository) -> laravel::Result<Access> {
        if repository.state != RepositoryState::Draft {
            return Ok(Access::allow());
        }

        match user {
            Some(user) => Self::own_people_only(user, repository).await,
            None => Ok(Access::deny_as_not_found()),
        }
    }

    /// The statistics are for anyone. A draft has none: its applications are only tests.
    pub fn view_statistics(_user: Option<&User>, repository: &Repository) -> Access {
        if repository.takes_tests() {
            Access::deny_as_not_found()
        } else {
            Access::allow()
        }
    }

    /// What the publications of a repository changed of its form is for those who build the form
    /// and for those who review what is answered to it. It tells of the nodes for the reviewers,
    /// so it isn't for applicants.
    pub async fn view_history(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Self::own_people_only(user, repository).await
    }

    /// Only the organization's members manage a repository: its details, its state and its teams.
    pub async fn update(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Ok(if manages(user.id, repository.organization_id).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    pub async fn close(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Self::update_when(
            user,
            repository,
            repository.can_be_closed(),
            lang::get!("Only a published repository can be closed."),
        )
        .await
    }

    pub async fn delete(user: &User, repository: &Repository) -> laravel::Result<Access> {
        // Checked first: closing a repository doesn't make its applications go away.
        if repository.has_applications_to_keep().await? {
            return Self::update_when(
                user,
                repository,
                false,
                lang::get!("A repository that has applications can't be deleted."),
            )
            .await;
        }

        Self::update_when(
            user,
            repository,
            repository.can_be_deleted(),
            lang::get!("A published repository can't be deleted. Close it first."),
        )
        .await
    }
}

impl RepositoryPolicy {
    /// The members of the repository's organization and of its teams.
    async fn own_people_only(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Ok(
            if manages(user.id, repository.organization_id).await? || repository.has_member(user).await? {
                Access::allow()
            } else {
                Access::deny_as_not_found()
            },
        )
    }

    /// What `update` answers, narrowed to the repositories whose state allows the action.
    async fn update_when(
        user: &User,
        repository: &Repository,
        allowed: bool,
        otherwise: String,
    ) -> laravel::Result<Access> {
        let access = Self::update(user, repository).await?;

        Ok(if access.allowed() && !allowed {
            Access::deny(otherwise)
        } else {
            access
        })
    }
}
