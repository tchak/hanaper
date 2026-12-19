use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::models::{Invites, Team, TeamInvitation, User};
use crate::policies::TeamInvitationPolicy;

/// Declines the invitation sent to the user, which keeps them from being invited again until it
/// expires.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    team: Team,
    invitation: TeamInvitation,
) -> laravel::Result<Redirect> {
    user.authorize(TeamInvitationPolicy::answer, &invitation).await?;

    team.decline(&invitation).await?;

    Notice::InvitationDeclined.flash()?;

    Ok(redirect!(teams::index))
}
