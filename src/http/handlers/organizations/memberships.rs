use laravel::auth::MustVerifyEmail;
use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::mail::InvitedToOrganization;
use crate::models::{Organization, OrganizationInvitation, OrganizationMembership, User};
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
    let user = User::first_where(User::email.eq(&input.email)).await?;

    if let Some(user) = &user {
        if organization.has_member(user).await? {
            invalid!(email => "This person is already a member of the organisation.");
        }

        if user.has_verified_email() {
            organization.add_member(user).await?;

            Notice::MemberAdded.flash()?;

            return Ok(Redirect::back());
        }
    }

    let invitation = organization
        .invitations()
        .filter(OrganizationInvitation::email.eq(&input.email))
        .first()
        .await?;

    match invitation {
        Some(invitation) if !invitation.is_expired() => {
            invalid!(email => "This person has already been invited.");
        }
        Some(mut invitation) => {
            update!(invitation {
                expires_at: OrganizationInvitation::expiry()
            })
            .await?;
        }
        None => {
            create!(OrganizationInvitation {
                organization: &organization,
                email: &input.email,
                expires_at: OrganizationInvitation::expiry(),
            })
            .await?;
        }
    }

    mail::to(&input.email)
        .queue(InvitedToOrganization::new(&organization, user.is_some())?)
        .await?;

    Notice::MemberInvited.flash()?;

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
