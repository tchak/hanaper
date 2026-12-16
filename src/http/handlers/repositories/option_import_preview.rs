use laravel::http::UploadedFile;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::repositories::option_imports::refused;
use crate::models::{Repository, Table, read_apart};
use crate::policies::RepositoryPolicy;

/// How many rows of a file are shown, and how much of each of their cells.
const ROWS: usize = 6;
const CELL_LENGTH: usize = 80;

/// How many rows are gone through to tell what each column has.
const SAMPLE: usize = 101;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct PreviewInput {
    #[validate(required, extensions("csv", "tsv", "txt", "xlsx", "ods"), max_kilobytes(5120))]
    file: UploadedFile,
}

/// Shows what a file is made of, for whoever imports options from it to say where they are in
/// it: its first rows, cut into their cells, and the types of the fields that each column can
/// fill in. Nothing is kept of it.
pub async fn store(_repository: Repository, Valid(input): Valid<PreviewInput>) -> laravel::Result<Json<Value>> {
    let bytes = input.file.bytes().await?;
    let (table, types) = read_apart(move || {
        let table = Table::first(&bytes, SAMPLE)?;
        let types = table.column_types();

        Ok((table, types))
    })
    .await?
    .map_err(|error| refused("file", error))?;
    let shown = |cell: &String| cell.chars().take(CELL_LENGTH).collect::<String>();
    let rows = table.rows().take(ROWS);
    let rows: Vec<Vec<String>> = rows.map(|cells| cells.iter().map(shown).collect()).collect();

    Ok(Json(json!({ "columns": table.width(), "rows": rows, "types": types })))
}
