pub mod merge;

use laravel::inertia::props;
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::applications::{self, answers_for_everyone, form_to_fill_in};
use crate::http::{Notice, render_application_page};
use crate::models::{Application, ApplicationChangeset, ChangesetKind, Overlay, Repository, User};
use crate::policies::ApplicationPolicy;

/// The form of a submitted application, for one of its owners to correct: main as it is now with
/// what they changed over it. Without a correction open, there is only the application to show.
pub async fn show(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    let correction = match application.can_be_corrected() {
        true => ApplicationChangeset::open_of(&application, ChangesetKind::OwnerCorrection, &user).await?,
        false => None,
    };
    let Some(correction) = correction else {
        return Ok(redirect!(applications::show, &application).into_response());
    };

    let mut repository = application.repository().first_or_fail().await?;
    repository.load(Repository::organization).await?;
    let (form, correction) = correction_to_fill_in(&application, &correction).await?;

    Ok(render_application_page(
        "Applications/Correction",
        lang::get!("Corrections to :name", name = repository.name),
        &repository,
        props! {
            application => json!({ "id": application.id }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": repository.organization.name }),
            form,
            correction,
        },
    )
    .into_response())
}

/// The form of a correction and the correction itself, as the page of either role takes them: main
/// as it is now with what the correction changes over it, and what it is held against.
pub(crate) async fn correction_to_fill_in(
    application: &Application,
    correction: &ApplicationChangeset,
) -> laravel::Result<(Value, Value)> {
    let schema = application.schema().await?;
    let overlay = Overlay::of(application, correction, &schema).await?;

    Ok((
        form_to_fill_in(&overlay.answers_to_edit().on(&schema), &schema).await?,
        json!({
            "id": correction.id,
            // What it is held against, which tells what it changes.
            "main": answers_for_everyone(&overlay.main(), &schema),
            "conflicts": overlay.conflicts(),
        }),
    ))
}

/// Opens a correction, or goes on with the one that is open.
pub async fn store(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    if !application.can_be_corrected() {
        Notice::ReviewStartedMeanwhile.flash()?;

        return Ok(redirect!(applications::show, &application));
    }

    if ApplicationChangeset::open_of(&application, ChangesetKind::ReviewerCorrection, &user)
        .await?
        .is_some()
    {
        Notice::CorrectionOpenAsReviewer.flash()?;

        return Ok(redirect!(applications::show, &application));
    }

    ApplicationChangeset::open(&application, ChangesetKind::OwnerCorrection, &user).await?;

    Ok(redirect!(show, &application))
}

/// Discards the correction, which leaves the application as it is.
pub async fn destroy(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    ApplicationChangeset::discard(&application, ChangesetKind::OwnerCorrection, &user).await?;

    Notice::CorrectionDiscarded.flash()?;

    Ok(redirect!(applications::show, &application))
}
