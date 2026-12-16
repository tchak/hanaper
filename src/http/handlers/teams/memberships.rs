use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::models::{Invites, Team, TeamMembership, User, Welcome};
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
    match team.welcome(&input.email).await? {
        Welcome::AlreadyMember => {
            invalid!(email => "This person is already a member of the team.");
        }
        Welcome::AlreadyInvited => {
            invalid!(email => "This person has already been invited.");
        }
        Welcome::TooManyInvited => {
            invalid!(email => "Too many invitations to the team are waiting for an answer. Cancel some, or wait for them to expire.");
        }
        Welcome::Added => Notice::MemberAdded.flash()?,
        Welcome::Invited => Notice::MemberInvited.flash()?,
    }

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, team: Team, membership: TeamMembership) -> laravel::Result<Redirect> {
    user.authorize(TeamPolicy::update, &team).await?;

    team.remove_member(membership).await?;

    Notice::MemberRemoved.flash()?;

    Ok(redirect!(teams::show, &team))
}
