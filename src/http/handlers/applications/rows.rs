use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::http::handlers::applications;
use crate::models::schema::NodeId;
use crate::models::{Application, RowRef, User};
use crate::policies::ApplicationPolicy;

/// A row the client adds to a repetition, named by the lid it made for it.
#[laravel::input]
#[validate(authorize(ApplicationPolicy::view, route))]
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
#[validate(authorize(ApplicationPolicy::view, route))]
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

impl RowParams {
    fn row(&self) -> laravel::Result<RowRef> {
        self.row.parse().map_err(|_| laravel::abort(404))
    }
}

/// Adds a row, and tells the client its id.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Valid(input): Valid<NewRow>,
) -> laravel::Result<Json<Value>> {
    let id = applications::write_to_open(&application, &user, Some(input.sequence), async |open| {
        open.add_row(&user, &input.repetition, input.lid, input.position, input.sequence)
            .await
    })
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
    let row = params.row()?;

    let id = applications::write_to_open(&application, &user, Some(input.sequence), async |open| {
        open.change_row(&user, &row, input.position, input.deleted, input.sequence)
            .await
    })
    .await?;

    Ok(Json(json!({ "id": id })))
}

/// Takes back what the editor's buffer changed of a row, and what it wrote in it.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    application: Application,
    Params(params): Params<RowParams>,
) -> laravel::Result<StatusCode> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    let row = params.row()?;

    applications::write_to_open(&application, &user, None, async |open| open.revert_row(&row).await).await?;

    Ok(StatusCode::NO_CONTENT)
}
