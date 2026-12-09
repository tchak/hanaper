use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::teams;
use crate::models::{Team, TeamInvitation, TeamPolicy, User};

pub async fn destroy(user: Authenticated<User>, team: Team, invitation: TeamInvitation) -> laravel::Result<Redirect> {
    user.authorize(TeamPolicy::update, &team).await?;

    invitation.delete().await?;

    Notice::InvitationCancelled.flash()?;

    Ok(redirect!(teams::show, &team))
}
