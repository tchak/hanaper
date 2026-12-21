pub mod acceptance;
pub mod rejection;

use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::models::{Invites, Team, TeamInvitation, User};
use crate::policies::TeamPolicy;

pub async fn destroy(user: Authenticated<User>, team: Team, invitation: TeamInvitation) -> laravel::Result<Redirect> {
    user.authorize(TeamPolicy::update, &team).await?;

    team.cancel(&invitation).await?;

    Notice::InvitationCancelled.flash()?;

    Ok(redirect!(teams::show, &team))
}
