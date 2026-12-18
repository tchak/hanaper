use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::models::schema::NodeId;
use crate::models::{Application, ApplicationChangeset, RowRef, User};
use crate::policies::ApplicationPolicy;

/// A row the client adds to a repetition, named by the lid it made for it.
#[laravel::input]
#[validate(authorize(ApplicationPolicy::write, route))]
pub struct NewRow {
    repetition: NodeId,
    lid: Uuid,
    /// Where it goes among the rows, as the client works it out from those around it.
    position: String,
    /// The sequence of main the editor was shown.
    #[validate(min_value(0))]
    sequence: i32,
}

/// A row moved, deleted or restored.
#[laravel::input]
#[validate(authorize(ApplicationPolicy::write, route))]
pub struct RowChange {
    position: Option<String>,
    deleted: Option<bool>,
    #[validate(min_value(0))]
    sequence: i32,
}

#[derive(Deserialize)]
pub struct RowParams {
    /// The id of the row, or its lid: see `RowRef`.
    row: String,
}

/// Adds a row, and tells the client its id.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Valid(input): Valid<NewRow>,
) -> laravel::Result<Json<Value>> {
    let id = ApplicationChangeset::draft_of(&application)
        .await?
        .add_row(&user, &input.repetition, input.lid, input.position, input.sequence)
        .await?;

    Ok(Json(json!({ "id": id })))
}

/// Moves, deletes or restores a row, and tells the client its id.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<RowParams>,
    Valid(input): Valid<RowChange>,
) -> laravel::Result<Json<Value>> {
    let row: RowRef = params.row.parse().map_err(|_| laravel::abort(404))?;

    let id = ApplicationChangeset::draft_of(&application)
        .await?
        .change_row(&user, &row, input.position, input.deleted, input.sequence)
        .await?;

    Ok(Json(json!({ "id": id })))
}
