use laravel::prelude::*;
use serde_json::{Value, json};

use super::AnswerParams;
use crate::models::{Application, Reader, RowRef, User};
use crate::policies::ApplicationPolicy;

/// Tells an applicant each answer their application had to a field since it was submitted.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<AnswerParams>,
) -> laravel::Result<Json<Value>> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    told(&application, &params, Reader::Applicant).await
}

/// The versions of the answer, as the reader is told of them.
pub(crate) async fn told(
    application: &Application,
    params: &AnswerParams,
    reader: Reader,
) -> laravel::Result<Json<Value>> {
    let field = params.key()?;
    let row = match &field.row {
        Some(RowRef::Id(row)) => Some(row),
        // What was merged has ids only.
        Some(RowRef::Lid(_)) => return Err(laravel::abort(404)),
        None => None,
    };
    let versions = application.versions_of(&field.node, row, reader).await?.or_abort(404)?;

    Ok(Json(json!({ "versions": versions })))
}
