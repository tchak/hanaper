use laravel::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::http::handlers::applications;
use crate::models::{Application, FieldKey, User};
use crate::policies::ApplicationPolicy;

/// The answer to a field, as the client sends it each time the field changes.
#[laravel::input]
#[validate(authorize(ApplicationPolicy::view, route))]
pub struct AnswerInput {
    /// The sequence of main the editor was shown.
    #[validate(min_value(0))]
    sequence: i32,
    /// Left out or null to clear the field.
    value: Option<Value>,
}

#[derive(Deserialize)]
pub struct AnswerParams {
    /// The key of the field: see `FieldKey`.
    answer: String,
}

impl AnswerParams {
    fn key(&self) -> laravel::Result<FieldKey> {
        self.answer.parse().map_err(|_| laravel::abort(404))
    }
}

/// Writes the answer to a field to the editor's buffer: see `ApplicationChangeset::write_answer`.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<AnswerParams>,
    Valid(input): Valid<AnswerInput>,
) -> laravel::Result<StatusCode> {
    let field = params.key()?;

    applications::write_to_open(&application, &user, Some(input.sequence), async |open| {
        open.write_answer(&user, &field, input.value, input.sequence).await
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Takes back what the editor's buffer changed of the answer to a field.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<AnswerParams>,
) -> laravel::Result<StatusCode> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    let field = params.key()?;

    applications::write_to_open(&application, &user, None, async |open| open.revert_answer(&field).await).await?;

    Ok(StatusCode::NO_CONTENT)
}
