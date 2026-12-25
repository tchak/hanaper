use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::applications::answers_for_reviewers;
use crate::http::handlers::repositories::applications::ensure_of;
use crate::models::{Application, ApplicationChangeset, ChangesetKind, Overlay, Reader, Repository, User};
use crate::policies::ApplicationPolicy;

/// Tells the reviewer what the application would be once their correction is merged, next to what it
/// is: the fields for the reviewers only that it fills in or hides, which its form doesn't have, are
/// only written then.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
) -> laravel::Result<Json<Value>> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    let correction = ApplicationChangeset::open_to(&application, ChangesetKind::ReviewerCorrection, &user)
        .await?
        .or_abort(404)?;
    let schema = application.schema().await?;
    let overlay = Overlay::of(&application, &correction, &schema).await?;

    Ok(Json(json!({
        "nodes": Reader::Reviewer.pages_of(&schema),
        "before": answers_for_reviewers(&overlay.main(), &schema),
        "after": answers_for_reviewers(&overlay.merged().await?, &schema),
    })))
}
