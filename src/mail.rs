use std::fmt;

use laravel::lang;
use laravel::mail::Mailable;
use laravel::prelude::*;
use laravel::time::tz::TimeZone;
use laravel::time::{ExactDuration, Timestamp};
use serde::{Serialize, Serializer};

use crate::http::handlers::{
    applications, creator_request, organizations, password_reset_links, profile, registrations, teams,
};
use crate::language::Language;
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
    /// The short id of the application.
    pub application: String,
    pub url: String,
    pub days: i64,
}

impl InvitedToApplication {
    pub fn new(
        application: &Application,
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
            application: application.short_id.to_string(),
            url: if registered {
                route!(applications::index)?
            } else {
                route!(registrations::create)?
            },
            days: invitation::DAYS_VALID,
        })
    }
}

/// Tells a user that an administrator let them create organizations.
#[derive(Mailable)]
#[mail(subject = "You can now create organisations")]
pub struct OrganizationsAllowed {
    pub url: String,
}

impl OrganizationsAllowed {
    pub fn new() -> laravel::Result<Self> {
        Ok(Self {
            url: route!(organizations::create)?,
        })
    }
}

/// Tells a user that their request to create organizations was refused, and why.
#[derive(Mailable)]
#[mail(subject = "Your request to create organisations was refused")]
pub struct OrganizationsRefused {
    pub reason: String,
    /// Where they ask again.
    pub url: String,
}

impl OrganizationsRefused {
    pub fn new(reason: String) -> laravel::Result<Self> {
        Ok(Self {
            reason,
            url: route!(creator_request::create)?,
        })
    }
}

/// Tells a user their password was changed, in case the change isn't theirs.
#[derive(Mailable)]
#[mail(subject = "Your password was changed")]
pub struct PasswordChanged {
    pub changed_at: Moment,
    /// Where someone who didn't change it takes their account back.
    pub url: String,
}

impl PasswordChanged {
    pub fn now() -> laravel::Result<Self> {
        Ok(Self {
            changed_at: Moment(laravel::now().timestamp()),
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
    pub added_at: Moment,
    pub url: String,
}

impl PasskeyAdded {
    pub fn new(passkey: &Passkey) -> laravel::Result<Self> {
        Ok(Self {
            name: passkey.name.clone(),
            added_at: Moment(passkey.created_at),
            url: route!(profile::security::show)?,
        })
    }
}

/// Tells a user that signing in to their account now takes a code, in case it isn't their doing.
#[derive(Mailable)]
#[mail(subject = "Two-factor authentication was turned on")]
pub struct TwoFactorEnabled {
    pub enabled_at: Moment,
    pub url: String,
}

impl TwoFactorEnabled {
    pub fn now() -> laravel::Result<Self> {
        Ok(Self {
            enabled_at: Moment(laravel::now().timestamp()),
            url: route!(profile::security::show)?,
        })
    }
}

/// Tells a user that signing in to their account no longer takes a code, in case it isn't their
/// doing.
#[derive(Mailable)]
#[mail(subject = "Two-factor authentication was turned off")]
pub struct TwoFactorDisabled {
    pub disabled_at: Moment,
    pub url: String,
}

impl TwoFactorDisabled {
    pub fn now() -> laravel::Result<Self> {
        Ok(Self {
            disabled_at: Moment(laravel::now().timestamp()),
            url: route!(profile::security::show)?,
        })
    }
}

/// Tells a user that someone gave their password, then one wrong code after another: if it isn't
/// them, their password is known to someone else.
#[derive(Mailable)]
#[mail(subject = "Wrong authentication codes were entered for your account")]
pub struct WrongCodesEntered {
    /// When signing in with the password takes codes again.
    pub held_until: Moment,
    /// Where someone who didn't enter them chooses another password.
    pub url: String,
}

impl WrongCodesEntered {
    pub fn held_for(duration: ExactDuration) -> laravel::Result<Self> {
        Ok(Self {
            held_until: Moment(laravel::now().timestamp() + std::time::Duration::from(duration)),
            url: route!(password_reset_links::create)?,
        })
    }
}

/// Tells a user that their account has a new access token, in case it isn't theirs.
#[derive(Mailable)]
#[mail(subject = "An access token was created for your account")]
pub struct AccessTokenCreated {
    pub name: String,
    pub created_at: Moment,
    pub expires_on: Day,
    pub url: String,
}

impl AccessTokenCreated {
    pub fn new(name: String, grant: &AccessGrant, expires_at: Timestamp) -> laravel::Result<Self> {
        Ok(Self {
            name,
            created_at: Moment(grant.created_at),
            expires_on: Day(expires_at),
            url: route!(profile::tokens::index)?,
        })
    }
}

/// Tells an owner of an application that it went from one state to another, and why when the
/// reviewer said so. It never says which reviewer: the owners only know that the team did.
#[derive(Mailable)]
#[mail(subject = Self::subject)]
pub struct ApplicationTransitioned {
    pub headline: Headline,
    /// What the application is made to.
    pub repository: String,
    pub organization: String,
    pub from_state: ApplicationState,
    pub to_state: ApplicationState,
    /// The owner who submitted it, when that is the transition.
    pub submitted_by: Option<String>,
    /// Whether its submission left it to its owners to correct, until its review starts.
    pub can_be_corrected: bool,
    /// Whether the application went on by itself, rather than by its reviewers.
    pub automatic: bool,
    pub reason: Option<String>,
    /// The short id of the application.
    pub application: String,
    pub url: String,
}

impl ApplicationTransitioned {
    pub fn new(
        transition: &ApplicationTransition,
        application: &Application,
        repository: &Repository,
        organization: &Organization,
        submitted_by: Option<&User>,
        can_be_corrected: bool,
    ) -> laravel::Result<Self> {
        let repository = repository.name.clone();

        Ok(Self {
            headline: Headline {
                from_state: transition.from_state,
                to_state: transition.to_state,
                repository: repository.clone(),
            },
            repository,
            organization: organization.name.clone(),
            from_state: transition.from_state,
            to_state: transition.to_state,
            submitted_by: submitted_by.map(|user| user.email.clone()),
            can_be_corrected,
            automatic: transition.is_automatic(),
            reason: transition.reason.clone(),
            application: application.short_id.to_string(),
            url: route!(applications::show, application)?,
        })
    }

    fn subject(&self) -> String {
        self.headline.to_string()
    }
}

/// What became of an application, in a sentence.
pub struct Headline {
    from_state: ApplicationState,
    to_state: ApplicationState,
    repository: String,
}

impl fmt::Display for Headline {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ApplicationState::{Approved, Dismissed, Draft, Rejected, Submitted, UnderReview};

        let name = &self.repository;

        formatter.write_str(&match (self.from_state, self.to_state) {
            (Draft, _) => lang::get!("Your application to :repository was submitted", repository = name),
            (Submitted, _) => lang::get!("Your application to :repository is under review", repository = name),
            (UnderReview, Submitted) => {
                lang::get!(
                    "The review of your application to :repository was cancelled",
                    repository = name
                )
            }
            (UnderReview, Approved) => lang::get!("Your application to :repository was approved", repository = name),
            (UnderReview, Rejected) => lang::get!("Your application to :repository was rejected", repository = name),
            (UnderReview, Dismissed) => lang::get!("Your application to :repository was dismissed", repository = name),
            _ => lang::get!(
                "Your application to :repository is under review again",
                repository = name
            ),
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
    pub expires_on: Day,
    /// The short id of the application.
    pub application: String,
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
            expires_on: Day(expires_at),
            application: application.short_id.to_string(),
            url: route!(applications::show, application)?,
        })
    }
}

/// Tells an owner of a draft that its repository closes soon, after which it can't be submitted.
#[derive(Mailable)]
#[mail(subject = "{repository} closes soon: your application has yet to be submitted")]
pub struct RepositoryClosing {
    /// What the application is made to.
    pub repository: String,
    pub organization: String,
    pub closes_at: Moment,
    /// The short id of the application.
    pub application: String,
    pub url: String,
}

impl RepositoryClosing {
    pub fn new(
        application: &Application,
        repository: &Repository,
        organization: &Organization,
        closes_at: Timestamp,
    ) -> laravel::Result<Self> {
        Ok(Self {
            repository: repository.name.clone(),
            organization: organization.name.clone(),
            closes_at: Moment(closes_at),
            application: application.short_id.to_string(),
            url: route!(applications::show, application)?,
        })
    }
}

/// A moment as an email writes it. The reader may be in any time zone, so it is said to be UTC.
#[derive(Clone, Copy, Debug)]
pub struct Moment(pub Timestamp);

impl fmt::Display for Moment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = self.0.to_zoned_datetime(TimeZone::UTC);
        let language = Language::current();

        formatter.write_str(&lang::get!(
            ":date at :time UTC",
            date = language.long_date(at.date()),
            time = language.time(at.time()),
        ))
    }
}

/// The day of a moment as an email writes it, in UTC.
#[derive(Clone, Copy, Debug)]
pub struct Day(pub Timestamp);

impl fmt::Display for Day {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let day = self.0.to_zoned_datetime(TimeZone::UTC).date();

        formatter.write_str(&Language::current().long_date(day))
    }
}

/// Has an email write these out when it is built rather than when it is made: only then is it in
/// the language of its recipient.
macro_rules! written_when_built {
    ($($type:ty),+) => {
        $(impl Serialize for $type {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        })+
    };
}

written_when_built!(Headline, Moment, Day);
