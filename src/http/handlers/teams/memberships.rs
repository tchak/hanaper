use laravel::auth::MustVerifyEmail;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::mail::InvitedToTeam;
use crate::models::{Organization, Team, TeamInvitation, TeamMembership, User};
use crate::policies::TeamPolicy;

#[laravel::input]
#[validate(authorize(TeamPolicy::update, route("team")))]
pub struct NewMember {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
}

/// Adds the person straight away when their address is confirmed, and invites them otherwise.
pub async fn store(team: Team, Valid(input): Valid<NewMember>) -> laravel::Result<Redirect> {
    let user = User::first_where(User::email.eq(&input.email)).await?;

    if let Some(user) = &user {
        if team.has_member(user).await? {
            invalid!(email => "This person is already a member of the team.");
        }

        if user.has_verified_email() {
            team.add_member(user).await?;

            Notice::MemberAdded.flash()?;

            return Ok(Redirect::back());
        }
    }

    let invitation = team
        .invitations()
        .filter(TeamInvitation::email.eq(&input.email))
        .first()
        .await?;

    match invitation {
        Some(invitation) if !invitation.is_expired() => {
            invalid!(email => "This person has already been invited.");
        }
        Some(mut invitation) => {
            update!(invitation {
                expires_at: TeamInvitation::expiry()
            })
            .await?;
        }
        None => {
            create!(TeamInvitation {
                team: &team,
                email: &input.email,
                expires_at: TeamInvitation::expiry(),
            })
            .await?;
        }
    }

    let organization = Organization::find_or_fail(team.organization_id).await?;

    mail::to(&input.email)
        .queue(InvitedToTeam::new(&team, &organization, user.is_some())?)
        .await?;

    Notice::MemberInvited.flash()?;

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, team: Team, membership: TeamMembership) -> laravel::Result<Redirect> {
    user.authorize(TeamPolicy::update, &team).await?;

    team.remove_member(membership).await?;

    Notice::MemberRemoved.flash()?;

    Ok(redirect!(teams::show, &team))
}
