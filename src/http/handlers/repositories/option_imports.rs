use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::models::schema::{ChoiceOption, NodeId, OptionId};
use crate::models::{Columns, ImportOutcome, OptionSet, ReadError, Repository, Table, listed, read_apart};
use crate::policies::RepositoryPolicy;

/// A list of options to import: a file that holds a table, of which a column has the labels and
/// another may have the values, or a text that has a label to a line.
#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct ImportInput {
    #[validate(extensions("csv", "tsv", "txt", "xlsx", "ods"), max_kilobytes(5120))]
    file: Option<UploadedFile>,
    #[validate(max_length(2_000_000))]
    text: Option<String>,
    /// Where the labels and the values are in the file, counted from 0: the labels are in its
    /// first column unless it says otherwise, and it has no values unless it says where.
    label_column: Option<usize>,
    value_column: Option<usize>,
    /// Whether the first row of the file names its columns.
    has_header: Option<bool>,
    /// The choice that is to take the import, when it is one of the draft, and the options its
    /// form lists, when it lists any: what the import is told apart from.
    node: Option<NodeId>,
    #[validate(max_items(100))]
    listed: Option<Vec<ListedInput>>,
}

#[laravel::input]
pub struct ListedInput {
    #[validate(max_length(200))]
    label: Option<String>,
    #[validate(max_length(200))]
    value: Option<String>,
}

/// Reads the options of a file or of a text and keeps them for a choice of the repository's form
/// to take when it is saved: see `Import`. Tells what the choice would then make of the options
/// it has, for whoever imports them to pick how it takes them.
pub async fn store(repository: Repository, Valid(input): Valid<ImportInput>) -> laravel::Result<Json<Value>> {
    let options = match (&input.file, &input.text) {
        (Some(file), _) => {
            let columns = Columns {
                label: input.label_column.unwrap_or(0),
                value: input.value_column,
                has_header: input.has_header.unwrap_or(false),
            };
            let bytes = file.bytes().await?;

            read_apart(move || Table::read(&bytes)?.options(columns))
                .await?
                .map_err(|error| refused("file", error))?
        }
        (None, Some(text)) => listed(text).map_err(|error| refused("text", error))?,
        (None, None) => return Err(refused("text", ReadError::NoOptions)),
    };

    let had = match (input.listed, &input.node) {
        (Some(listed), _) => listed.into_iter().map(ListedInput::into_option).collect(),
        (None, Some(node)) => repository.options_of(node).await?,
        (None, None) => Vec::new(),
    };
    let first: Vec<&str> = options.iter().take(3).map(|option| option.label.as_str()).collect();
    let outcome = ImportOutcome::of(&had, &options);
    let import = OptionSet::import(&repository, &options).await?;

    Ok(Json(json!({
        "id": import.id,
        "count": options.len(),
        "first": first,
        "replace": outcome.replace,
        "add": outcome.add,
    })))
}

impl ListedInput {
    fn into_option(self) -> ChoiceOption {
        ChoiceOption {
            id: OptionId::default(),
            label: self.label.unwrap_or_default(),
            value: self.value,
        }
    }
}

/// What keeps a file or a text from being read, as an error on its field: the lines that have
/// something wrong are each told of.
pub(super) fn refused(field: &str, error: ReadError) -> laravel::Error {
    let mut errors = InvalidInput::new();

    match error {
        ReadError::Lines { problems, others } => {
            for problem in problems {
                errors.add(field, problem.to_string());
            }

            if others > 0 {
                errors.add(field, format!("{others} more lines have something wrong."));
            }
        }
        error => {
            errors.add(field, error.to_string());
        }
    }

    errors.into()
}
