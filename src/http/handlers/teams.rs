pub mod invitations;
pub mod memberships;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::organizations;
use crate::http::{Notice, SingleLine};
use crate::models::{Invitation, Organization, Team, TeamInvitation, TeamMembership, User};
use crate::policies::TeamPolicy;

#[laravel::input(fills = Team)]
#[validate(authorize(TeamPolicy::update, route))]
pub struct TeamChanges {
    #[validate(required, max_length(255), SingleLine)]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let teams: Vec<_> = Team::with_member(&user)
        .with(Team::organization)
        .with_count((Team::memberships, Team::repositories, Team::applications))
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?
        .iter()
        .map(|team| {
            json!({
                "id": team.id,
                "name": team.name,
                "description": team.description,
                "organization": team.organization.name,
                "members_count": team.memberships.count(),
                "repositories_count": team.repositories.count(),
                // Only a submitted application has a team.
                "applications_count": team.applications.count(),
            })
        })
        .collect();

    let confirmed = user.confirmed_addresses().await?;

    let invitations: Vec<_> = TeamInvitation::waiting_for(&user)
        .with((
            TeamInvitation::team.with(Team::organization),
            TeamInvitation::invited_by,
        ))
        .order_by(TeamInvitation::created_at)
        .order_by(TeamInvitation::id)
        .get()
        .await?
        .iter()
        .map(|invitation| {
            json!({
                "id": invitation.id,
                "email": invitation.email,
                // Only a confirmed address's invitations can be answered.
                "confirmed": confirmed.contains(&invitation.email),
                "expires_at": invitation.expires_at,
                "invited_by": invitation.invited_by.as_ref().map(|inviter| &inviter.email),
                "team": { "id": invitation.team_id, "name": invitation.team.name },
                "organization": invitation.team.organization.name,
            })
        })
        .collect();

    Ok(inertia::render("Teams/Index", props! { teams, invitations }))
}

pub async fn show(user: Authenticated<User>, team: Team) -> laravel::Result<Page> {
    user.authorize(TeamPolicy::view, &team).await?;

    let can_update = user.can(TeamPolicy::update, &team).await?;
    let organization = Organization::find_or_fail(team.organization_id).await?;

    let members: Vec<_> = team
        .memberships()
        .with(TeamMembership::user)
        .order_by(TeamMembership::created_at)
        .order_by(TeamMembership::id)
        .get()
        .await?
        .iter()
        .map(|membership| {
            json!({
                "id": membership.id,
                "user_id": membership.user_id,
                "email": membership.user.email,
            })
        })
        .collect();

    // Who has been invited is for the people who can invite.
    let invitations: Vec<_> = if can_update {
        team.invitations()
            .order_by(TeamInvitation::email)
            .get()
            .await?
            .iter()
            .map(|invitation| {
                json!({
                    "id": invitation.id,
                    "email": invitation.email,
                    "expires_at": invitation.expires_at,
                    "expired": invitation.is_expired(),
                "declined_at": invitation.declined_at,
                })
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Teams/Show",
        props! {
            team,
            organization => json!({ "id": organization.id, "name": organization.name }),
            members,
            invitations,
            // Its last member can't be removed while a repository relies on the team.
            must_keep_a_member => team.is_relied_on().await?,
            can => json!({ "update": can_update }),
        },
    ))
}

pub async fn edit(user: Authenticated<User>, team: Team) -> laravel::Result<Page> {
    user.authorize(TeamPolicy::update, &team).await?;

    let organization = Organization::find_or_fail(team.organization_id).await?;
    let can = json!({ "delete": user.can(TeamPolicy::delete, &team).await? });

    Ok(inertia::render(
        "Teams/Edit",
        props! {
            team,
            organization => json!({ "id": organization.id, "name": organization.name }),
            can,
        },
    ))
}

pub async fn update(mut team: Team, Valid(input): Valid<TeamChanges>) -> laravel::Result<Redirect> {
    update!(team { ..input }).await?;

    Notice::TeamUpdated.flash()?;

    Ok(redirect!(show, &team))
}

pub async fn destroy(user: Authenticated<User>, team: Team) -> laravel::Result<Redirect> {
    user.authorize(TeamPolicy::delete, &team).await?;

    let organization_id = team.organization_id;

    team.delete_unused().await?;

    Notice::TeamDeleted.flash()?;

    Ok(redirect!(organizations::teams::index, organization_id))
}
