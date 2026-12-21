pub mod merge;

use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::Notice;
use crate::http::handlers::applications::{self, answers_for_everyone, form_to_fill_in};
use crate::models::{Application, ApplicationChangeset, Overlay, Repository, User};
use crate::policies::ApplicationPolicy;

/// The form of a submitted application, for one of its owners to correct: main as it is now with
/// what they changed over it. Without a correction open, there is only the application to show.
pub async fn show(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    let correction = match application.can_be_corrected() {
        true => ApplicationChangeset::correction_of(&application, &user).await?,
        false => None,
    };
    let Some(correction) = correction else {
        return Ok(redirect!(applications::show, &application).into_response());
    };

    let mut repository = application.repository().await?;
    repository.load(Repository::organization).await?;
    let schema = application.schema().await?;
    let overlay = Overlay::of(&application, &correction, &schema).await?;

    Ok(inertia::render(
        "Applications/Correction",
        props! {
            application => json!({ "id": application.id }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": repository.organization.name }),
            form => form_to_fill_in(&overlay.form(), &schema).await?,
            correction => json!({
                "id": correction.id,
                // What it is held against, which tells what it changes.
                "main": answers_for_everyone(&overlay.main(), &schema),
                "conflicts": overlay.conflicts(),
            }),
        },
    )
    .into_response())
}

/// Opens a correction, or goes on with the one that is open.
pub async fn store(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    if !application.can_be_corrected() {
        Notice::ReviewStartedMeanwhile.flash()?;

        return Ok(redirect!(applications::show, &application));
    }

    ApplicationChangeset::open_correction(&application, &user).await?;

    Ok(redirect!(show, &application))
}

/// Discards the correction, which leaves the application as it is.
pub async fn destroy(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    ApplicationChangeset::discard_correction(&application, &user).await?;

    Notice::CorrectionDiscarded.flash()?;

    Ok(redirect!(applications::show, &application))
}
