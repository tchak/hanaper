use laravel::mail::Mailable;
use laravel::prelude::*;

use crate::http::handlers::{organizations, registrations, sessions, teams};
use crate::models::{Organization, OrganizationInvitation, Team, TeamInvitation};

/// Tells someone that an organization is waiting for them to confirm their email address.
#[derive(Mailable)]
#[mail(subject = "You've been invited to join {organization}")]
pub struct InvitedToOrganization {
    pub organization: String,
    pub registered: bool,
    pub url: String,
    pub days: i64,
}

impl InvitedToOrganization {
    pub fn new(organization: &Organization, registered: bool) -> laravel::Result<Self> {
        Ok(Self {
            organization: organization.name.clone(),
            registered,
            url: account_url(registered)?,
            days: OrganizationInvitation::DAYS_VALID,
        })
    }
}

/// Where an invited person goes to get, or get back into, the account their invitation waits for.
fn account_url(registered: bool) -> laravel::Result<String> {
    if registered {
        route!(sessions::create)
    } else {
        route!(registrations::create)
    }
}

#[derive(Mailable)]
#[mail(subject = "You've been added to {organization}")]
pub struct AddedToOrganization {
    pub organization: String,
    pub url: String,
}

impl AddedToOrganization {
    pub fn new(organization: &Organization) -> laravel::Result<Self> {
        Ok(Self {
            organization: organization.name.clone(),
            url: route!(organizations::show, organization)?,
        })
    }
}

/// Tells someone that a team is waiting for them to confirm their email address.
#[derive(Mailable)]
#[mail(subject = "You've been invited to join the {team} team")]
pub struct InvitedToTeam {
    pub team: String,
    pub organization: String,
    pub registered: bool,
    pub url: String,
    pub days: i64,
}

impl InvitedToTeam {
    pub fn new(team: &Team, organization: &Organization, registered: bool) -> laravel::Result<Self> {
        Ok(Self {
            team: team.name.clone(),
            organization: organization.name.clone(),
            registered,
            url: account_url(registered)?,
            days: TeamInvitation::DAYS_VALID,
        })
    }
}

#[derive(Mailable)]
#[mail(subject = "You've been added to the {team} team")]
pub struct AddedToTeam {
    pub team: String,
    pub organization: String,
    pub url: String,
}

impl AddedToTeam {
    pub fn new(team: &Team, organization: &Organization) -> laravel::Result<Self> {
        Ok(Self {
            team: team.name.clone(),
            organization: organization.name.clone(),
            url: route!(teams::show, team)?,
        })
    }
}

/// Tells a user their password was changed, in case the change isn't theirs.
#[derive(Mailable)]
#[mail(subject = "Your password was changed")]
pub struct PasswordChanged {
    /// When, written out: the reader may be in any timezone, so it is said to be UTC.
    pub changed_at: String,
}

impl PasswordChanged {
    pub fn now() -> Self {
        Self {
            changed_at: laravel::now().format("%-d %B %Y at %H:%M UTC"),
        }
    }
}
