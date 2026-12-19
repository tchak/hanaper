use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::models::{Addable, Invites, Team, TeamMembership, User, Welcome};
use crate::policies::TeamPolicy;

#[laravel::input]
#[validate(authorize(TeamPolicy::update, route), rules = Self::rules)]
pub struct NewMember {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
}

impl NewMember {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: Team = request.bound().await?;

        Ok(rules.field("email", [Rule::custom(Addable(team))]))
    }
}

/// Adds the person straight away when their address is confirmed, and invites them otherwise.
pub async fn store(team: Team, Valid(input): Valid<NewMember>) -> laravel::Result<Redirect> {
    match team.welcome(&input.email).await? {
        // The rule already looked, but somebody else may have added them meanwhile.
        Welcome::Refused(refusal) => {
            invalid!(email => refusal.message::<Team>());
        }
        Welcome::Added => Notice::MemberAdded.flash()?,
        Welcome::Invited => Notice::MemberInvited.flash()?,
    }

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    team: Team,
    membership: TeamMembership,
) -> laravel::Result<Redirect> {
    user.authorize(TeamPolicy::remove_member, (&team, &membership)).await?;

    let leaving = membership.user_id == user.id;

    team.remove_member(membership).await?;

    // Unless they manage its organization, the team is no longer theirs to see.
    if leaving {
        Notice::TeamLeft.flash()?;

        return Ok(redirect!(teams::index));
    }

    Notice::MemberRemoved.flash()?;

    Ok(redirect!(teams::show, &team))
}
