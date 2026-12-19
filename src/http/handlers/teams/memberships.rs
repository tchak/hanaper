use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::models::{Invitable, Invites, Team, TeamMembership, User};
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

        Ok(rules.field("email", [Rule::custom(Invitable(team))]))
    }
}

/// Invites the person, who joins once they accept.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    team: Team,
    Valid(input): Valid<NewMember>,
) -> laravel::Result<Redirect> {
    // The rule already looked, but somebody else may have invited them meanwhile.
    if let Err(refusal) = team.invite(&input.email, &user).await? {
        invalid!(email => refusal.message::<Team>());
    }

    Notice::MemberInvited.flash()?;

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
