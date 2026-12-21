use laravel::prelude::*;
use serde_json::Value;

use crate::http::handlers::applications::rows::{self, NewRow, RowChange, RowParams};
use crate::http::handlers::repositories::applications::ensure_of;
use crate::models::{Application, ChangesetKind, Repository, User};
use crate::policies::ApplicationPolicy;

/// Adds a row to the reviewer's correction, and tells the client its id.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Valid(input): Valid<NewRow>,
) -> laravel::Result<Json<Value>> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    rows::add(&application, ChangesetKind::ReviewerCorrection, &user, input).await
}

/// Moves, deletes or restores a row, and tells the client its id.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Params(params): Params<RowParams>,
    Valid(input): Valid<RowChange>,
) -> laravel::Result<Json<Value>> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    rows::change(&application, ChangesetKind::ReviewerCorrection, &user, &params, input).await
}

/// Takes back what the reviewer's correction changed of a row, and what it wrote in it.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Params(params): Params<RowParams>,
) -> laravel::Result<StatusCode> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    rows::revert(&application, ChangesetKind::ReviewerCorrection, &user, &params).await
}
