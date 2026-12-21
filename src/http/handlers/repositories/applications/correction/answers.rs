use laravel::prelude::*;

use crate::http::handlers::applications::answers::{self, AnswerInput, AnswerParams};
use crate::http::handlers::repositories::applications::ensure_of;
use crate::models::{Application, ChangesetKind, Repository, User};
use crate::policies::ApplicationPolicy;

/// Writes the answer to a field to the reviewer's correction.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Params(params): Params<AnswerParams>,
    Valid(input): Valid<AnswerInput>,
) -> laravel::Result<StatusCode> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    answers::write(&application, ChangesetKind::ReviewerCorrection, &user, &params, input).await
}

/// Takes back what the reviewer's correction changed of the answer to a field.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Params(params): Params<AnswerParams>,
) -> laravel::Result<StatusCode> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    answers::revert(&application, ChangesetKind::ReviewerCorrection, &user, &params).await
}
