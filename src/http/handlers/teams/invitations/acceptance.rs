use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::models::{Invites, Team, TeamInvitation, User};
use crate::policies::TeamInvitationPolicy;

/// Makes the user a member, as the invitation sent to them asks.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    team: Team,
    invitation: TeamInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(TeamInvitationPolicy::answer, &invitation).await?;

    team.accept(&invitation, &user).await?;

    Notice::InvitationAccepted.flash()?;

    Ok(redirect!(teams::show, &team))
}
