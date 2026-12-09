use laravel::mail::Mailable;
use laravel::prelude::*;

use crate::http::handlers::{organizations, registrations, sessions};
use crate::models::{Organization, OrganizationInvitation};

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
        let url = if registered {
            route!(sessions::create)?
        } else {
            route!(registrations::create)?
        };

        Ok(Self {
            organization: organization.name.clone(),
            registered,
            url,
            days: OrganizationInvitation::DAYS_VALID,
        })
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
