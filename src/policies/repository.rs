use laravel::auth::{Access, policy};

use crate::models::{Repository, User};

pub struct RepositoryPolicy;

#[policy]
impl RepositoryPolicy {
    /// A repository is visible to the members of its teams and to the members of its organization.
    pub async fn view(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Ok(
            if repository.is_managed_by(user).await? || repository.has_member(user).await? {
                Access::allow()
            } else {
                Access::deny_as_not_found()
            },
        )
    }

    /// Only the organization's members change a repository's details and teams.
    pub async fn update(user: &User, repository: &Repository) -> laravel::Result<Access> {
        if repository.is_managed_by(user).await? {
            return Ok(Access::allow());
        }

        Ok(if repository.has_member(user).await? {
            Access::deny("Only members of the organisation can manage its repositories.")
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Publishes a draft, or reopens a closed repository.
    pub async fn publish(user: &User, repository: &Repository) -> laravel::Result<Access> {
        Self::update_when(
            user,
            repository,
            repository.can_be_published(),
            "This repository is already published.",
        )
        .await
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
