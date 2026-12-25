use laravel::auth::{Access, policy};

use crate::models::{Repository, RepositoryView, User};

pub struct RepositoryViewPolicy;

#[policy]
impl RepositoryViewPolicy {
    /// Reviewers rename and set up their own views, for as long as they review the repository,
    /// and know nothing of anyone else's.
    pub async fn update(user: &User, view: &RepositoryView) -> laravel::Result<Access> {
        let reviews = Repository::with_member(user)
            .filter(Repository::id.eq(view.repository_id))
            .exists();

        Ok(if view.user_id == user.id && reviews.await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Along with the applications it shows, which they review.
    pub async fn export(user: &User, view: &RepositoryView) -> laravel::Result<Access> {
        Self::update(user, view).await
    }

    pub async fn delete(user: &User, view: &RepositoryView) -> laravel::Result<Access> {
        Self::update(user, view).await
    }
}
