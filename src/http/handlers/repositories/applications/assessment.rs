//! What a reviewer answers in the fields for the reviewers only, which is a changeset of the kind
//! `Review`: `review` is where the review of an application starts and is cancelled.

pub mod answers;
pub mod fields;
pub mod merge;
pub mod rows;

use laravel::prelude::*;
use serde::Serialize;

use super::ensure_of;
use crate::http::Notice;
use crate::http::handlers::applications::review_to_fill_in;
use crate::http::handlers::repositories::applications;
use crate::models::schema::NodeId;
use crate::models::{Application, ApplicationChangeset, ChangesetKind, Repository, User};
use crate::policies::ApplicationPolicy;

/// Where the reviewer is in the application, which the page they are sent to shows them again.
#[laravel::query]
#[derive(Serialize)]
pub struct Place {
    /// The page of the form.
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<NodeId>,
    /// The key of the first field of the card they answer from: see `FieldKey`.
    #[validate(max_length(100))]
    #[serde(skip_serializing_if = "Option::is_none")]
    card: Option<String>,
}

/// The application with the fields for the reviewers only to fill in. Without a review open, there
/// is only the application to show.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    let Some(review) = ApplicationChangeset::open_of(&application, ChangesetKind::Review, &user).await? else {
        return Ok(redirect!(applications::show, (&repository, &application)).into_response());
    };
    let review = review_to_fill_in(&application, &review).await?;

    Ok(applications::page(&user, &repository, application, Some(review))
        .await?
        .into_response())
}

/// Opens a review, or goes on with the one that is open, at the card it is opened from.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Query(place): Query<Place>,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    ApplicationChangeset::open(&application, ChangesetKind::Review, &user).await?;

    Ok(redirect!(show, (&repository, &application)).with_query(place))
}

/// Discards the review, which leaves the application as it is.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Query(place): Query<Place>,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    ApplicationChangeset::discard(&application, ChangesetKind::Review, &user).await?;

    Notice::AssessmentDiscarded.flash()?;

    Ok(redirect!(applications::show, (&repository, &application)).with_query(place))
}
