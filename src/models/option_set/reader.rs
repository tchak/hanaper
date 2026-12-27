use std::borrow::Cow;
use std::fmt;
use std::iter;

use csv::{ReaderBuilder, Trim};
use encoding_rs::{UTF_8, WINDOWS_1252};
use laravel::lang;
use laravel::task;
use serde::Serialize;
use tokio::sync::Semaphore;

use super::{Cells, ImportedOption, OptionSet, sheet};
use crate::models::schema::{Alike, Distinct, Fill, FillColumn, MAX_CELL, NodeId, NodeType};
use crate::text;

/// The rows of a file that holds a table, each cut into its cells, with the line of the file it
/// starts on. A file that writes its table as text is read in the encoding it says it is in or,
/// when it says nothing, as UTF-8 if it reads as such and as Windows-1252 otherwise, which is
/// what a spreadsheet saves. Its cells are told apart by whichever of a comma, a semicolon, a
/// tab or a bar cuts its first rows the same way. An Excel or OpenDocument spreadsheet is read
/// for its first sheet, whose rows that have nothing are left out: see `sheet::rows`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    rows: Vec<(u64, Vec<String>)>,
    /// The line of the row that opens a quote nothing closes, which has it take the lines after it.
    left_open: Option<u64>,
}

/// How many files are read at once. One may take seconds to read and a hundred megabytes or so,
/// which the others wait for rather than add to.
pub const READERS: usize = 2;

static READING: Semaphore = Semaphore::const_new(READERS);

/// Reads a file away from the threads that answer requests, which it would keep from every
/// other request for as long as it takes, and once fewer files than `READERS` are being read.
pub async fn read_apart<T: Send + 'static>(read: impl FnOnce() -> T + Send + 'static) -> laravel::Result<T> {
    let turn = READING.acquire().await?;

    // The turn goes with the reading, which goes on when whoever asked for it no longer waits.
    let read = task::spawn_blocking(move || {
        let _turn = turn;

        read()
    })
    .await?;

    Ok(read)
}

/// Where the options are in a table, and what they fill in other fields with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Columns {
    pub label: usize,
    pub value: Option<usize>,
    /// Whether the first row names the columns, and so holds no option.
    pub has_header: bool,
    /// The columns that other fields are filled in from, each with its field.
    pub fills: Vec<(usize, NodeId)>,
}

/// The types of the fields that can be filled in from each column of a table, going by its rows:
/// by the first one, which may name the columns, and by the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ColumnTypes {
    pub first: Vec<Vec<NodeType>>,
    pub others: Vec<Vec<NodeType>>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    #[error("{}", lang::get!("This file can't be read. It has to be a CSV, an Excel (.xlsx) or an OpenDocument (.ods) file."))]
    NotText,
    #[error("{}", lang::get!("This file is not a spreadsheet. It has to be a CSV, an Excel (.xlsx) or an OpenDocument (.ods) file."))]
    NotATable,
    #[error("{}", lang::get!("This spreadsheet can't be read. Saving it again, or as CSV, may help."))]
    Unreadable,
    #[error("{}", lang::get!("This spreadsheet holds too much to be read. Keeping only the options in it, or saving it as CSV, may help."))]
    TooLarge,
    #[error("{}", lang::get!("There is no option to import."))]
    NoOptions,
    #[error("{}", lang::get!("A choice can have :max options.", max = OptionSet::MAX_OPTIONS))]
    TooManyOptions,
    #[error("{}", lang::choice!(.0, "The file has :count column.", "The file has :count columns."))]
    NoSuchColumn(usize),
    /// What is wrong with the first lines that have something wrong, and how many more do.
    #[error("{}", lang::get!("Some lines can't be imported."))]
    Lines { problems: Vec<LineProblem>, others: usize },
}

/// What keeps a line from being an option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineProblem {
    NoLabel { line: u64 },
    TooLong { line: u64 },
    Unreadable { line: u64 },
    LeftOpen { line: u64 },
    SameLabel { line: u64, first: u64, label: String },
    SameValue { line: u64, first: u64, value: String },
}

impl fmt::Display for LineProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&match self {
            LineProblem::NoLabel { line } => lang::get!("Line :line has a value and no label.", line = line),
            LineProblem::TooLong { line } => lang::get!(
                "Line :line is too long: a label or a value has :max characters at most.",
                line = line,
                max = MAX_LENGTH,
            ),
            LineProblem::Unreadable { line } => {
                lang::get!(
                    "Line :line has a line break or a character that can't be shown.",
                    line = line
                )
            }
            LineProblem::LeftOpen { line } => lang::get!(
                "Line :line opens a quotation mark that nothing closes: the lines after it were read as one cell.",
                line = line
            ),
            LineProblem::SameLabel { line, first, label } => lang::get!(
                "Lines :first and :line have the same label, `:label`.",
                first = first,
                line = line,
                label = label,
            ),
            LineProblem::SameValue { line, first, value } => lang::get!(
                "Lines :first and :line have the same value, `:value`.",
                first = first,
                line = line,
                value = value,
            ),
        })
    }
}

/// How long a label or a value is at most, as in the form of a choice.
const MAX_LENGTH: usize = 200;

/// How many of the lines that have something wrong are told of.
const MAX_PROBLEMS: usize = 5;

/// How many rows are gone through to tell what the cells of a file are told apart by.
const SAMPLE: usize = 20;

impl Table {
    /// How many rows a file has at most: an option to a row, a header, and as many rows again
    /// that say nothing.
    const MAX_ROWS: usize = 2 * OptionSet::MAX_OPTIONS;

    /// How many of the columns of a file are read. Those further on are left out.
    pub(super) const MAX_COLUMNS: usize = 100;

    pub fn read(bytes: &[u8]) -> Result<Table, ReadError> {
        let table = Self::first(bytes, Self::MAX_ROWS + 1)?;

        if table.rows.len() > Self::MAX_ROWS {
            return Err(ReadError::TooManyOptions);
        }

        Ok(table)
    }

    /// The first rows of a file, to show what it is made of.
    pub fn first(bytes: &[u8], rows: usize) -> Result<Table, ReadError> {
        if sheet::is_packed(bytes) {
            return Ok(Table {
                rows: sheet::rows(bytes, rows)?,
                left_open: None,
            });
        }

        let text = decoded(bytes)?;
        let delimiter = delimiter(&text);
        let mut records = records(&text, delimiter);
        let rows: Vec<_> = records.by_ref().take(rows).collect();
        // Only the last cell of the text can be, which runs to its end. A row of more cells than
        // are read doesn't have its last one to tell.
        let left_open = rows
            .last()
            .filter(|(_, cells)| cells.len() < Self::MAX_COLUMNS && is_left_open(&text, cells))
            .filter(|_| records.next().is_none())
            .map(|(line, _)| *line);

        Ok(Table { rows, left_open })
    }

    /// How many columns the table has: as many as its row with the most cells.
    pub fn width(&self) -> usize {
        self.rows.iter().map(|(_, cells)| cells.len()).max().unwrap_or(0)
    }

    pub fn rows(&self) -> impl Iterator<Item = &[String]> {
        self.rows.iter().map(|(_, cells)| cells.as_slice())
    }

    /// The options the table has, a row each. A row that has neither a label nor a value is
    /// none.
    pub fn options(&self, columns: Columns) -> Result<Vec<ImportedOption>, ReadError> {
        if self.rows.is_empty() {
            return Err(ReadError::NoOptions);
        }

        // The rows it took are not there to be told of, whichever column it is in.
        if let Some(line) = self.left_open {
            return Err(ReadError::Lines {
                problems: vec![LineProblem::LeftOpen { line }],
                others: 0,
            });
        }

        let width = self.width();

        let filling = columns.fills.iter().map(|(column, _)| *column);

        if iter::once(columns.label)
            .chain(columns.value)
            .chain(filling)
            .any(|column| column >= width)
        {
            return Err(ReadError::NoSuchColumn(width));
        }

        let cell = |cells: &'_ [String], column: usize| cells.get(column).map_or("", String::as_str).to_owned();
        let rows = self.rows.iter().skip(usize::from(columns.has_header));

        options(rows.map(|(line, cells)| Line {
            number: *line,
            label: cell(cells, columns.label),
            value: columns.value.map(|column| cell(cells, column)).unwrap_or_default(),
            cells: filled(cells, &columns.fills),
        }))
    }

    /// The fields that are filled in from the columns, with what the first row calls each column
    /// when it names them.
    pub fn fills(&self, columns: &Columns) -> Vec<Fill> {
        let names = self.rows().next().filter(|_| columns.has_header).unwrap_or_default();

        columns
            .fills
            .iter()
            .map(|(column, node)| {
                let name = names
                    .get(*column)
                    .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "));
                let name = name.filter(|name| !text::is_invisible(name) && !text::breaks_the_line(name));

                Fill {
                    node: node.clone(),
                    column: Some(FillColumn {
                        index: *column,
                        header: name.map(|name| name.chars().take(MAX_LENGTH).collect()),
                    }),
                }
            })
            .collect()
    }

    /// What can be filled in from each column, going by the rows that were read. A text can be
    /// from any, and so can a choice, whose options the table knows nothing of. Any other field
    /// can be from a column that has nothing else than what the field takes, blank cells aside.
    pub fn column_types(&self) -> ColumnTypes {
        let types = |rows: &[(u64, Vec<String>)]| {
            (0..self.width())
                .map(|column| {
                    let cells = || rows.iter().filter_map(|(_, cells)| cells.get(column));
                    let is_taken_by = |node_type: &NodeType| {
                        matches!(node_type, NodeType::Text | NodeType::TextLong | NodeType::Choice)
                            || cells().all(|cell| text::is_invisible(cell) || node_type.read(cell).is_some())
                    };

                    NodeType::ALL
                        .into_iter()
                        .filter(|node_type| node_type.can_be_filled_in() && is_taken_by(node_type))
                        .collect()
                })
                .collect()
        };
        let (first, others) = self.rows.split_at(self.rows.len().min(1));

        ColumnTypes {
            first: types(first),
            others: types(others),
        }
    }
}

/// A row of a table, or a line of a list, as it is read for an option.
struct Line {
    number: u64,
    label: String,
    value: String,
    cells: Cells,
}

/// The cells of a row that other fields are filled in from, without the blank ones. Of one that is
/// too long for any field, no more is kept than it takes to tell.
fn filled(cells: &[String], fills: &[(usize, NodeId)]) -> Cells {
    fills
        .iter()
        .filter_map(|(column, node)| Some((node.clone(), cells.get(*column)?)))
        .map(|(node, cell)| (node, cell.chars().take(MAX_CELL + 1).collect()))
        .collect()
}

/// The options of a list that was typed or pasted, a label to a line.
pub fn listed(text: &str) -> Result<Vec<ImportedOption>, ReadError> {
    options((1..).zip(text.lines()).map(|(number, label)| Line {
        number,
        label: label.trim().to_owned(),
        value: String::new(),
        cells: Cells::default(),
    }))
}

/// The options that the lines make, whose labels and values may be blank. They
/// are held to what the form of a choice takes of those that are typed: a label or a value that
/// shows nothing is blank.
fn options(lines: impl Iterator<Item = Line>) -> Result<Vec<ImportedOption>, ReadError> {
    let mut options = Vec::new();
    let mut problems = Vec::new();
    let mut others = 0;
    let mut distinct = Distinct::default();

    for Line {
        number: line,
        label,
        value,
        cells,
    } in lines
    {
        let value = Some(value).filter(|value| !text::is_invisible(value));

        if text::is_invisible(&label) && value.is_none() {
            continue;
        }

        let is_too_long = |text: &str| text.chars().count() > MAX_LENGTH;
        let texts = || [Some(label.as_str()), value.as_deref()].into_iter().flatten();

        let problem = if text::is_invisible(&label) {
            Some(LineProblem::NoLabel { line })
        } else if texts().any(is_too_long) {
            Some(LineProblem::TooLong { line })
        } else if texts().any(text::breaks_the_line) {
            Some(LineProblem::Unreadable { line })
        } else {
            match distinct.take(line, &label, value.as_deref()) {
                Err(Alike::Label(first)) => Some(LineProblem::SameLabel { line, first, label }),
                Err(Alike::Value(first)) => {
                    let value = value.unwrap_or_default();

                    Some(LineProblem::SameValue { line, first, value })
                }
                Ok(()) => {
                    options.push(ImportedOption { label, value, cells });

                    None
                }
            }
        };

        match problem {
            Some(problem) if problems.len() < MAX_PROBLEMS => problems.push(problem),
            Some(_) => others += 1,
            None => (),
        }

        if options.len() > OptionSet::MAX_OPTIONS {
            return Err(ReadError::TooManyOptions);
        }
    }

    if !problems.is_empty() {
        return Err(ReadError::Lines { problems, others });
    }

    if options.is_empty() {
        return Err(ReadError::NoOptions);
    }

    Ok(options)
}

fn decoded(bytes: &[u8]) -> Result<Cow<'_, str>, ReadError> {
    // Goes by the mark a file starts with, when it has one, which says it is in UTF-8 or UTF-16.
    let (text, _, is_malformed) = UTF_8.decode(bytes);
    let text = match is_malformed {
        true => WINDOWS_1252.decode_without_bom_handling(bytes).0,
        false => text,
    };

    // No text has any, and what a spreadsheet saves as its own has many.
    if text.contains('\0') {
        return Err(ReadError::NotText);
    }

    Ok(text)
}

/// What cuts the most of the first rows into as many cells as the first one, and into the most
/// cells. A file of one column is cut by none, and read as one that commas cut.
fn delimiter(text: &str) -> u8 {
    let consistency = |delimiter: &u8| {
        let widths: Vec<usize> = records(text, *delimiter)
            .take(SAMPLE)
            .map(|(_, cells)| cells.len())
            .collect();
        let first = widths.first().copied().unwrap_or(0);
        let same = widths.iter().filter(|width| **width == first).count();

        if first > 1 { (same, first) } else { (0, 0) }
    };

    // The last of the best is picked: the comma, when nothing tells them apart.
    b"|\t;,".iter().copied().max_by_key(consistency).unwrap_or(b',')
}

/// Whether the last cell of the row that the text ends with opens a quote that nothing closes, and
/// took other lines for it: the text then ends without the quote that would close it, which is one
/// more than those the cell has, written twice each.
fn is_left_open(text: &str, cells: &[String]) -> bool {
    let quotes = text.trim_end().bytes().rev().take_while(|byte| *byte == b'"').count();

    quotes % 2 == 0 && cells.last().is_some_and(|cell| cell.contains('\n'))
}

/// The rows of the text, with the lines they start on. What can't be read of it ends them.
fn records(text: &str, delimiter: u8) -> impl Iterator<Item = (u64, Vec<String>)> {
    ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .trim(Trim::All)
        .from_reader(text.as_bytes())
        .into_records()
        .map_while(Result::ok)
        .map(|record| {
            let line = record.position().map_or(0, |position| {
                // It is where the row before ends: the rest of its line end comes first, then the
                // lines that have nothing.
                let ahead = text.as_bytes()[position.byte() as usize..].iter();
                let ends = ahead.take_while(|byte| matches!(byte, b'\r' | b'\n'));

                position.line() + ends.filter(|byte| **byte == b'\n').count() as u64
            });

            (
                line,
                record.iter().take(Table::MAX_COLUMNS).map(str::to_owned).collect(),
            )
        })
}
