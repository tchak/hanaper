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
}
