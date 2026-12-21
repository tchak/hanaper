use laravel::prelude::*;
use serde_json::Value;

use crate::http::handlers::applications::fields::FieldParams;
use crate::http::handlers::applications::fields::options::{self, Asked};
use crate::http::handlers::repositories::applications::ensure_of;
use crate::models::schema::Audience;
use crate::models::{Application, Repository, User};
use crate::policies::ApplicationPolicy;

/// Tells a reviewer the options of a choice of the form they correct, as an applicant is told them.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
    Params(params): Params<FieldParams>,
    Query(asked): Query<Asked>,
) -> laravel::Result<Json<Value>> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    options::found(&application, Audience::Everyone, &params, asked).await
}
