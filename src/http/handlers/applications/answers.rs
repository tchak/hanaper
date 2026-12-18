use laravel::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::http::handlers::applications;
use crate::models::{Application, ApplicationChangeset, FieldKey, User};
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

/// Writes the answer to a field to the editor's buffer: see `ApplicationChangeset::write_answer`.
/// The owners write to the draft, until it is submitted.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<AnswerParams>,
    Valid(input): Valid<AnswerInput>,
) -> laravel::Result<StatusCode> {
    let field: FieldKey = params.answer.parse().map_err(|_| laravel::abort(404))?;

    let written = async {
        ApplicationChangeset::draft_of(&application)
            .await?
            .write_answer(&user, &field, input.value, input.sequence)
            .await
    }
    .await;

    applications::unless_submitted(&application, written).await?;

    Ok(StatusCode::NO_CONTENT)
}
