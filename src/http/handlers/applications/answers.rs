pub mod versions;

use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::applications;
use crate::models::{Application, ChangesetKind, FieldKey, FilledFields, User};
use crate::policies::ApplicationPolicy;

/// The answer to a field, as the client sends it each time the field changes.
#[laravel::input]
#[validate(authorize(ApplicationPolicy::edit, route))]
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

/// Writes the answer to a field to the draft or to the owner's correction.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<AnswerParams>,
    Valid(input): Valid<AnswerInput>,
) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    write(&application, ChangesetKind::OwnerCorrection, &user, &params, input).await
}

/// Takes back what the owner's correction changed of the answer to a field.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<AnswerParams>,
) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    revert(&application, ChangesetKind::OwnerCorrection, &user, &params).await
}

/// Writes the answer to a field to the editor's buffer: see `ApplicationChangeset::write_answer`.
pub(crate) async fn write(
    application: &Application,
    kind: ChangesetKind,
    editor: &User,
    params: &AnswerParams,
    input: AnswerInput,
) -> laravel::Result<Response> {
    let field = params.key()?;

    let filled = applications::write_to_open(application, kind, editor, Some(input.sequence), async |open| {
        open.write_answer(editor, &field, input.value, input.sequence).await
    })
    .await?;

    Ok(saved(filled))
}

/// Takes back what the editor's buffer changed of the answer to a field.
pub(crate) async fn revert(
    application: &Application,
    kind: ChangesetKind,
    editor: &User,
    params: &AnswerParams,
) -> laravel::Result<Response> {
    let field = params.key()?;

    let filled = applications::write_to_open(application, kind, editor, None, async |open| {
        open.revert_answer(&field).await
    })
    .await?;

    Ok(saved(filled))
}

/// Tells the client what the fields that a choice fills in are answered by now, by their ids: they
/// are in the row of the choice. There is nothing to tell of any other field.
fn saved(filled: FilledFields) -> Response {
    match filled.is_empty() {
        true => StatusCode::NO_CONTENT.into_response(),
        false => Json(json!({ "filled": filled })).into_response(),
    }
}
