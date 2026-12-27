pub mod answers;
pub mod fields;
pub mod merge;
pub mod outcome;
pub mod rows;

use laravel::inertia::props;
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use super::{applicant, ensure_of};
use crate::http::handlers::applications::correction::correction_to_fill_in;
use crate::http::handlers::repositories::applications;
use crate::http::{Notice, render_application_page};
use crate::models::{Application, ApplicationChangeset, ChangesetKind, Organization, Repository, User};
use crate::policies::ApplicationPolicy;

/// The form of an application submitted to the reviewer's team, for them to correct as one of its
/// owners would: the fields for the reviewers only are left out. Without a correction open, there
/// is only the application to show.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application)?;

    let correction = match application.can_be_corrected() {
        true => ApplicationChangeset::open_of(&application, ChangesetKind::ReviewerCorrection, &user).await?,
        false => None,
    };
    let Some(correction) = correction else {
        return Ok(redirect!(applications::show, (&repository, &application)).into_response());
    };

    application.load(Application::submitted_by).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let (form, correction) = correction_to_fill_in(&application, &correction).await?;

    Ok(render_application_page(
        "Repositories/ApplicationCorrection",
        lang::get!(
            "Corrections to the application from :email",
            email = applicant(&application)
        ),
        &repository,
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "name": organization.name }),
            application => json!({
                "id": application.id,
                "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
            }),
            form,
            correction,
        },
    )
    .into_response())
}

/// Opens a correction, or goes on with the one that is open.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application)?;

    if !application.can_be_corrected() {
        Notice::ReviewStartedMeanwhile.flash()?;

        return Ok(redirect!(applications::show, (&repository, &application)));
    }

    if ApplicationChangeset::open_of(&application, ChangesetKind::OwnerCorrection, &user)
        .await?
        .is_some()
    {
        Notice::CorrectionOpenAsOwner.flash()?;

        return Ok(redirect!(applications::show, (&repository, &application)));
    }

    ApplicationChangeset::open(&application, ChangesetKind::ReviewerCorrection, &user).await?;

    Ok(redirect!(show, (&repository, &application)))
}

/// Discards the correction, which leaves the application as it is.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application)?;

    ApplicationChangeset::discard(&application, ChangesetKind::ReviewerCorrection, &user).await?;

    Notice::CorrectionDiscarded.flash()?;

    Ok(redirect!(applications::show, (&repository, &application)))
}
