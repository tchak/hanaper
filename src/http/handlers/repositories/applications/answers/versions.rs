use laravel::prelude::*;
use serde_json::Value;

use crate::http::handlers::applications::answers::{AnswerParams, versions};
use crate::http::handlers::repositories::applications::ensure_of;
use crate::models::{Application, Reader, Repository, User};
use crate::policies::ApplicationPolicy;

/// Tells a reviewer each answer an application had to a field since it was submitted, those for the
/// reviewers only included.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Params(params): Params<AnswerParams>,
) -> laravel::Result<Json<Value>> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    versions::told(&application, &params, Reader::Reviewer).await
}
