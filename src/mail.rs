use laravel::mail::Mailable;
use laravel::prelude::*;

use crate::http::handlers::{applications, organizations, password_reset_links, profile, registrations, teams};
use crate::models::{Organization, Passkey, Repository, Team, User, UserEmail, invitation};

/// Tells someone that an organization invites them to join it, which they accept or decline once
/// they are signed in.
#[derive(Mailable)]
#[mail(subject = "You've been invited to join {organization}")]
pub struct InvitedToOrganization {
    pub organization: String,
    /// The address of whoever sent the invitation.
    pub inviter: String,
    pub registered: bool,
    pub url: String,
    pub days: i64,
}

impl InvitedToOrganization {
    pub fn new(organization: &Organization, inviter: &User, registered: bool) -> laravel::Result<Self> {
        Ok(Self {
            organization: organization.name.clone(),
            inviter: inviter.email.clone(),
            registered,
            url: if registered {
                route!(organizations::index)?
            } else {
                route!(registrations::create)?
            },
            days: invitation::DAYS_VALID,
        })
    }
}

/// Tells someone that a team invites them to join it, which they accept or decline once they are
/// signed in.
#[derive(Mailable)]
#[mail(subject = "You've been invited to join the {team} team")]
pub struct InvitedToTeam {
    pub team: String,
    pub organization: String,
    /// The address of whoever sent the invitation.
    pub inviter: String,
    pub registered: bool,
    pub url: String,
    pub days: i64,
}

impl InvitedToTeam {
    pub fn new(team: &Team, organization: &Organization, inviter: &User, registered: bool) -> laravel::Result<Self> {
        Ok(Self {
            team: team.name.clone(),
            organization: organization.name.clone(),
            inviter: inviter.email.clone(),
            registered,
            url: if registered {
                route!(teams::index)?
            } else {
                route!(registrations::create)?
            },
            days: invitation::DAYS_VALID,
        })
    }
}

/// Tells someone that the owners of an application invite them to own it with them, which they
/// accept or decline once they are signed in.
#[derive(Mailable)]
#[mail(subject = "You've been invited to an application to {repository}")]
pub struct InvitedToApplication {
    /// What the application is made to.
    pub repository: String,
    pub organization: String,
    /// The address of whoever sent the invitation.
    pub inviter: String,
    pub registered: bool,
    pub url: String,
    pub days: i64,
}

impl InvitedToApplication {
    pub fn new(
        repository: &Repository,
        organization: &Organization,
        inviter: &User,
        registered: bool,
    ) -> laravel::Result<Self> {
        Ok(Self {
            repository: repository.name.clone(),
            organization: organization.name.clone(),
            inviter: inviter.email.clone(),
            registered,
            url: if registered {
                route!(applications::index)?
            } else {
                route!(registrations::create)?
            },
            days: invitation::DAYS_VALID,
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
