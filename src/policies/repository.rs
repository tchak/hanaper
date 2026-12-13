use laravel::auth::{Access, policy};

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
            Access::deny("Only members of the teams assigned to this repository can review its applications.")
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Anyone applies to a repository that has been published. A draft is for its own people to
    /// try out: the members of its organization and of its teams. To anyone else, it isn't there yet.
    pub async fn apply(user: &User, repository: &Repository) -> laravel::Result<Access> {
        if repository.state != RepositoryState::Draft {
            return Ok(Access::allow());
        }

        Ok(
            if manages(user.id, repository.organization_id).await? || repository.has_member(user).await? {
                Access::allow()
            } else {
                Access::deny_as_not_found()
            },
        )
    }

    /// What the publications of a repository changed of its form is for those who build the form
    /// and for those who review what is answered to it. It tells of the nodes for the reviewers,
    /// so it isn't for applicants.
    pub async fn view_history(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Ok(
            if manages(user.id, repository.organization_id).await? || repository.has_member(user).await? {
                Access::allow()
            } else {
                Access::deny_as_not_found()
            },
        )
    }

    /// Only the organization's members manage a repository: its details, its state and its teams.
    pub async fn update(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Ok(if manages(user.id, repository.organization_id).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Publishes a draft, the changes to the form of a published repository, or reopens a closed
    /// one, which takes someone to review its applications and a form that is complete.
    pub async fn publish(user: &User, repository: &Repository) -> laravel::Result<Access> {
        let access = Self::update(user, repository).await?;

        if !access.allowed() {
            return Ok(access);
        }

        Ok(match repository.publication().await?.refusal() {
            Some(refusal) => Access::deny(refusal),
            None => access,
        })
    }

    pub async fn close(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Self::update_when(
            user,
            repository,
            repository.can_be_closed(),
            "Only a published repository can be closed.",
        )
        .await
    }

    pub async fn delete(user: &User, repository: &Repository) -> laravel::Result<Access> {
        // Checked first: closing a repository doesn't make its applications go away.
        if repository.has_applications().await? {
            return Self::update_when(
                user,
                repository,
                false,
                "A repository that has applications can't be deleted.",
            )
            .await;
        }

        Self::update_when(
            user,
            repository,
            repository.can_be_deleted(),
            "A published repository can't be deleted. Close it first.",
        )
        .await
    }
}

impl RepositoryPolicy {
    /// What `update` answers, narrowed to the repositories whose state allows the action.
    async fn update_when(
        user: &User,
        repository: &Repository,
        allowed: bool,
        otherwise: &'static str,
    ) -> laravel::Result<Access> {
        let access = Self::update(user, repository).await?;

        Ok(if access.allowed() && !allowed {
            Access::deny(otherwise)
        } else {
            access
        })
    }
}
