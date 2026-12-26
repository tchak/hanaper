use laravel::http::UploadedFile;
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde_json::{Value, json};

use crate::models::schema::{Cells, ChoiceOption, ChoiceOptions, NodeId, NodeKind, OptionId};
use crate::models::{Columns, ImportOutcome, OptionSet, ReadError, Repository, Table, listed, read_apart};
use crate::policies::RepositoryPolicy;

/// A list of options to import: a file that holds a table, of which a column has the labels and
/// another may have the values, or a text that has a label to a line.
#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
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
    /// The fields of the form that picking an option fills in, and the columns of the file that
    /// have what with.
    #[validate(max_items(20))]
    fills: Option<Vec<FillInput>>,
    /// The choice that is to take the import, when it is one of the draft, and the options its
    /// form lists, when it lists any: what the import is told apart from.
    node: Option<NodeId>,
    #[validate(max_items(100))]
    listed: Option<Vec<ListedInput>>,
}

#[laravel::input]
pub struct FillInput {
    column: usize,
    node: NodeId,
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
/// it has, for whoever imports them to pick how it takes them, and how many of the cells that are
/// to fill in a field can't: those are passed over when an option is picked. For a choice, they are
/// the ones that name none of its options.
pub async fn store(repository: Repository, Valid(input): Valid<ImportInput>) -> laravel::Result<Json<Value>> {
    let mut choices = Vec::new();
    let (options, fills, mut unread) = match (&input.file, &input.text) {
        (Some(file), _) => {
            let filled = filled(&repository, input.fills.unwrap_or_default()).await?;
            let kinds: Vec<NodeKind> = filled.iter().map(|(.., kind)| kind.clone()).collect();
            choices = (0..).zip(&kinds).filter_map(options_of).collect();
            let columns = Columns {
                label: input.label_column.unwrap_or(0),
                value: input.value_column,
                has_header: input.has_header.unwrap_or(false),
                fills: filled.into_iter().map(|(column, node, _)| (column, node)).collect(),
            };
            let bytes = file.bytes().await?;

            read_apart(move || {
                let table = Table::read(&bytes)?;
                let fills = table.fills(&columns);
                let options = table.options(columns)?;
                let unread: Vec<usize> = fills
                    .iter()
                    .zip(kinds)
                    .map(|(fill, kind)| unread(options.iter().map(|option| &option.cells), &fill.node, &kind))
                    .collect();

                Ok((options, fills, unread))
            })
            .await?
            .map_err(|error| refused("file", error))?
        }
        (None, Some(text)) => {
            let options = listed(text).map_err(|error| refused("text", error))?;

            (options, Vec::new(), Vec::new())
        }
        (None, None) => return Err(refused("text", ReadError::NoOptions)),
    };

    // The options of a choice are not there to be looked up while the file is read.
    for (place, theirs) in choices {
        let field = &fills[place].node;
        let cells = || options.iter().filter_map(|option| option.cells.get(field));
        let named = OptionSet::naming(&theirs, cells()).await?;

        unread[place] = cells().filter(|cell| !named.contains(cell.trim())).count();
    }

    let had = match (input.listed, &input.node) {
        (Some(listed), _) => listed.into_iter().map(ListedInput::into_option).collect(),
        (None, Some(node)) => repository.options_of(node).await?,
        (None, None) => Vec::new(),
    };
    let first: Vec<&str> = options.iter().take(3).map(|option| option.label.as_str()).collect();
    let outcome = ImportOutcome::of(&had, &options);
    let told: Vec<Value> = fills
        .iter()
        .zip(unread)
        .map(|(fill, unread)| json!({ "node": fill.node, "column": fill.column, "unread": unread }))
        .collect();
    let import = OptionSet::import(&repository, &options, fills).await?;

    Ok(Json(json!({
        "id": import.id,
        "count": options.len(),
        "first": first,
        "replace": outcome.replace,
        "add": outcome.add,
        "fills": told,
    })))
}

/// The fields of the draft to fill in, each with what it is and a column of its own, so that no more
/// is kept of a file than it has. Whether the choice can fill them in from where it is depends on
/// where that is once it is saved: see `Schema::settle_fills`.
async fn filled(repository: &Repository, fills: Vec<FillInput>) -> laravel::Result<Vec<(usize, NodeId, NodeKind)>> {
    if fills.is_empty() {
        return Ok(Vec::new());
    }

    let draft = repository.draft_revision().first_or_fail().await?;
    let mut filled: Vec<(usize, NodeId, NodeKind)> = Vec::with_capacity(fills.len());

    for FillInput { column, node } in fills {
        let kind = draft.schema.node(&node).map(|node| node.attributes.kind.clone());
        let Some(kind) = kind.filter(|kind| kind.node_type().can_be_filled_in()) else {
            invalid!("fills" => lang::get!("One of the fields to fill in is no longer there, or can't be filled in from a file."));
        };

        if filled.iter().any(|(_, other, _)| *other == node) {
            invalid!("fills" => lang::get!("A field can only be filled in from one column."));
        }

        if filled.iter().any(|(other, ..)| *other == column) {
            invalid!("fills" => lang::get!("A column can only fill in one field."));
        }

        filled.push((column, node, kind));
    }

    Ok(filled)
}

/// The options of the field to fill in, when it is a choice, with its place among those to fill in.
fn options_of((place, kind): (usize, &NodeKind)) -> Option<(usize, ChoiceOptions)> {
    match kind {
        NodeKind::Choice { options, .. } => Some((place, options.clone())),
        _ => None,
    }
}

/// How many of the cells that are there to fill in the field have nothing it takes.
fn unread<'a>(cells: impl Iterator<Item = &'a Cells>, field: &NodeId, kind: &NodeKind) -> usize {
    cells
        .filter_map(|cells| cells.get(field))
        .filter(|cell| kind.read(cell).is_err())
        .count()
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
                errors.add(
                    field,
                    lang::choice!(
                        others,
                        ":count more line has something wrong.",
                        ":count more lines have something wrong.",
                    ),
                );
            }
        }
        error => {
            errors.add(field, error.to_string());
        }
    }

    errors.into()
}
