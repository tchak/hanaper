use laravel::db;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Invites, Organization, OrganizationMembership, User, Welcome};
use crate::policies::OrganizationPolicy;

#[laravel::input]
#[validate(authorize(OrganizationPolicy::update, route("organization")))]
pub struct NewMember {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
}

/// Adds the person straight away when their address is confirmed, and invites them otherwise.
pub async fn store(organization: Organization, Valid(input): Valid<NewMember>) -> laravel::Result<Redirect> {
    match organization.welcome(&input.email).await? {
        Welcome::AlreadyMember => {
            invalid!(email => "This person is already a member of the organisation.");
        }
        Welcome::AlreadyInvited => {
            invalid!(email => "This person has already been invited.");
        }
        Welcome::TooManyInvited => {
            invalid!(email => "Too many invitations to the organisation are waiting for an answer. Cancel some, or wait for them to expire.");
        }
        Welcome::Added => Notice::MemberAdded.flash()?,
        Welcome::Invited => Notice::MemberInvited.flash()?,
    }

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    organization: Organization,
    membership: OrganizationMembership,
) -> laravel::Result<Redirect> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    let leaving = membership.user_id == user.id;

    db::transaction(async |_| {
        // Removals of the same organization wait for each other here, so two members leaving at
        // once can't empty it.
        Organization::query()
            .filter(Organization::id.eq(organization.id))
            .lock_for_update()
            .first()
            .await?;

        if organization.memberships().count().await? <= 1 {
            return Err(laravel::abort_with(
                409,
                "An organisation must keep at least one member.",
            ));
        }

        membership.delete().await
    })
    .await?;

    if leaving {
        Notice::OrganizationLeft.flash()?;

        return Ok(redirect!(organizations::index));
    }

    Notice::MemberRemoved.flash()?;

    Ok(redirect!(organizations::members::index, &organization))
}
