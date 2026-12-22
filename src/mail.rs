use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::{applications, organizations, password_reset_links, profile, registrations, teams};
use crate::models::{
    AccessGrant, Application, ApplicationState, ApplicationTransition, Organization, Passkey, Repository, Team, User,
    UserEmail, invitation,
};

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

/// Tells a user that their account has a new access token, in case it isn't theirs.
#[derive(Mailable)]
#[mail(subject = "An access token was created for your account")]
pub struct AccessTokenCreated {
    pub name: String,
    /// When, written out: the reader may be in any timezone, so it is said to be UTC.
    pub created_at: String,
    pub expires_on: String,
    pub url: String,
}

impl AccessTokenCreated {
    pub fn new(grant: &AccessGrant, expires_at: Timestamp) -> laravel::Result<Self> {
        Ok(Self {
            name: grant.name.clone(),
            created_at: grant.created_at.format("%-d %B %Y at %H:%M UTC"),
            expires_on: expires_at.format("%-d %B %Y"),
            url: route!(profile::tokens::index)?,
        })
    }
}

/// Tells an owner of an application that it went from one state to another, and why when the
/// reviewer said so. It never says which reviewer: the owners only know that the team did.
#[derive(Mailable)]
#[mail(subject = "{headline}")]
pub struct ApplicationTransitioned {
    pub headline: String,
    /// What the application is made to.
    pub repository: String,
    pub organization: String,
    pub from_state: ApplicationState,
    pub to_state: ApplicationState,
    /// The owner who submitted it, when that is the transition.
    pub submitted_by: Option<String>,
    pub reason: Option<String>,
    pub url: String,
}

impl ApplicationTransitioned {
    pub fn new(
        transition: &ApplicationTransition,
        application: &Application,
        repository: &Repository,
        organization: &Organization,
        submitted_by: Option<&User>,
    ) -> laravel::Result<Self> {
        use ApplicationState::{Approved, Dismissed, Draft, Rejected, Submitted, UnderReview};

        let repository = repository.name.clone();
        let headline = match (transition.from_state, transition.to_state) {
            (Draft, _) => format!("Your application to {repository} was submitted"),
            (Submitted, _) => format!("Your application to {repository} is under review"),
            (UnderReview, Submitted) => format!("The review of your application to {repository} was cancelled"),
            (UnderReview, Approved) => format!("Your application to {repository} was approved"),
            (UnderReview, Rejected) => format!("Your application to {repository} was rejected"),
            (UnderReview, Dismissed) => format!("Your application to {repository} was dismissed"),
            _ => format!("Your application to {repository} is under review again"),
        };

        Ok(Self {
            headline,
            repository,
            organization: organization.name.clone(),
            from_state: transition.from_state,
            to_state: transition.to_state,
            submitted_by: submitted_by.map(|user| user.email.clone()),
            reason: transition.reason.clone(),
            url: route!(applications::show, application)?,
        })
    }
}

/// Tells an owner of a draft that it is about to be deleted, as nobody wrote to it for long.
#[derive(Mailable)]
#[mail(subject = "Your application to {repository} is about to be deleted")]
pub struct DraftExpiring {
    /// What the application is made to.
    pub repository: String,
    pub organization: String,
    pub expires_on: String,
    pub url: String,
}

impl DraftExpiring {
    pub fn new(
        application: &Application,
        repository: &Repository,
        organization: &Organization,
        expires_at: Timestamp,
    ) -> laravel::Result<Self> {
        Ok(Self {
            repository: repository.name.clone(),
            organization: organization.name.clone(),
            expires_on: expires_at.format("%-d %B %Y"),
            url: route!(applications::show, application)?,
        })
    }
}
