mod application;
mod organization;
mod passkey;
mod repository;
mod repository_view;
mod team;
mod user_email;

pub use application::ApplicationPolicy;
pub use organization::OrganizationPolicy;
pub use passkey::PasskeyPolicy;
pub use repository::RepositoryPolicy;
pub use repository_view::RepositoryViewPolicy;
pub use team::TeamPolicy;
pub use user_email::UserEmailPolicy;

use laravel::str::Uuid;

use crate::models::OrganizationMembership;

/// Whether the user belongs to the organization, which is what lets them manage it, its teams and
/// its repositories. The abilities a page checks mostly come down to this, so it is asked once per
/// request.
#[laravel::once]
async fn manages(user_id: Uuid, organization_id: Uuid) -> laravel::Result<bool> {
    OrganizationMembership::query()
        .filter(OrganizationMembership::organization_id.eq(organization_id))
        .filter(OrganizationMembership::user_id.eq(user_id))
        .exists()
        .await
}
