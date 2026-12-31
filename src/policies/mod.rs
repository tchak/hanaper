mod access_grant;
mod application;
mod application_invitation;
mod organization;
mod organization_invitation;
mod passkey;
mod repository;
mod repository_view;
mod team;
mod team_invitation;
mod user;
mod user_email;

pub use access_grant::AccessGrantPolicy;
pub use application::ApplicationPolicy;
pub use application_invitation::ApplicationInvitationPolicy;
pub use organization::OrganizationPolicy;
pub use organization_invitation::OrganizationInvitationPolicy;
pub use passkey::PasskeyPolicy;
pub use repository::RepositoryPolicy;
pub use repository_view::RepositoryViewPolicy;
pub use team::TeamPolicy;
pub use team_invitation::TeamInvitationPolicy;
pub use user::UserPolicy;
pub use user_email::UserEmailPolicy;

use laravel::auth::Access;
use laravel::lang;
use laravel::str::Uuid;

use crate::models::{AccessGrant, Granted, Invitation, OrganizationMembership, Permission, User, UserEmail};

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

/// Whether the grant the request was authenticated with lets it do what is `needed` with the
/// resource. A request authenticated by a session has no grant: what the user can do is all
/// there is to check. Nothing calls it yet, as no route that takes a token does anything a grant
/// could refuse.
pub async fn granted(resource: Granted, needed: Permission) -> laravel::Result<bool> {
    let Some(id) = AccessGrant::current_id() else {
        return Ok(true);
    };

    // A grant revoked since permits nothing: it must not pass for a request that has none.
    match AccessGrant::remembered(id).await? {
        Some(grant) => grant.permits(resource, needed).await,
        None => Ok(false),
    }
}

/// Whether the user can answer the invitation: it has to be sent to one of the addresses they
/// confirmed, and still wait for an answer. To anyone else, an owner of the address who hasn't
/// confirmed it included, it isn't there.
async fn invitee(user: &User, invitation: &impl Invitation) -> laravel::Result<Access> {
    let sent_to_them = user
        .emails()
        .filter(UserEmail::email.eq(invitation.email()))
        .filter(UserEmail::verified_at.is_not_null())
        .exists()
        .await?;

    Ok(if !sent_to_them {
        Access::deny_as_not_found()
    } else if !invitation.is_waiting() {
        Access::deny(lang::get!("This invitation is no longer waiting for an answer."))
    } else {
        Access::allow()
    })
}
