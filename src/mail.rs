use laravel::mail::Mailable;
use laravel::prelude::*;

use crate::http::handlers::{organizations, password_reset_links, profile, registrations, sessions, teams};
use crate::models::{Organization, OrganizationInvitation, Passkey, Team, TeamInvitation, UserEmail};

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
    /// Where someone who didn't change it takes their account back.
    pub url: String,
}

impl PasswordChanged {
    pub fn now() -> laravel::Result<Self> {
        Ok(Self {
            changed_at: laravel::now().format("%-d %B %Y at %H:%M UTC"),
            url: route!(password_reset_links::create)?,
        })
    }
}

/// Asks whoever reads an address added to an account to confirm that it is theirs.
#[derive(Mailable)]
#[mail(subject = "Confirm your email address")]
pub struct ConfirmEmailAddress {
    pub email: String,
    pub url: String,
    pub minutes: i64,
}

impl ConfirmEmailAddress {
    pub fn new(email: &UserEmail) -> laravel::Result<Self> {
        Ok(Self {
            email: email.email.clone(),
            url: laravel::url::temporary_signed_route(
                profile::emails::verification::show,
                UserEmail::MINUTES_TO_CONFIRM.minutes(),
                email,
            )?,
            minutes: UserEmail::MINUTES_TO_CONFIRM,
        })
    }
}

/// Tells the address that was a user's primary one which address replaced it, in case the change
/// isn't theirs.
#[derive(Mailable)]
#[mail(subject = "Your primary email address was changed")]
pub struct PrimaryEmailChanged {
    pub email: String,
}

impl PrimaryEmailChanged {
    pub fn new(email: &UserEmail) -> Self {
        Self {
            email: email.email.clone(),
        }
    }
}

/// Tells a user that their account has a new passkey, in case it isn't theirs.
#[derive(Mailable)]
#[mail(subject = "A passkey was added to your account")]
pub struct PasskeyAdded {
    pub name: String,
    /// When, written out: the reader may be in any timezone, so it is said to be UTC.
    pub added_at: String,
    pub url: String,
}

impl PasskeyAdded {
    pub fn new(passkey: &Passkey) -> laravel::Result<Self> {
        Ok(Self {
            name: passkey.name.clone(),
            added_at: passkey.created_at.format("%-d %B %Y at %H:%M UTC"),
            url: route!(profile::show)?,
        })
    }
}
