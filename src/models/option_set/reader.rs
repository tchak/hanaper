use std::borrow::Cow;
use std::fmt;

use csv::{ReaderBuilder, Trim};
use encoding_rs::{UTF_8, WINDOWS_1252};
use laravel::task;
use tokio::sync::Semaphore;

use super::{ImportedOption, OptionSet, sheet};
use crate::models::schema::{Alike, Distinct};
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
}

/// How many files are read at once. One may take seconds to read and tens of megabytes, which
/// the others wait for rather than add to.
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

/// Where the options are in a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Columns {
    pub label: usize,
    pub value: Option<usize>,
    /// Whether the first row names the columns, and so holds no option.
    pub has_header: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    #[error("This file can't be read. It has to be a CSV, an Excel (.xlsx) or an OpenDocument (.ods) file.")]
    NotText,
    #[error("This file is not a spreadsheet. It has to be a CSV, an Excel (.xlsx) or an OpenDocument (.ods) file.")]
    NotATable,
    #[error("This spreadsheet can't be read. Saving it again, or as CSV, may help.")]
    Unreadable,
    #[error(
        "This spreadsheet holds too much to be read. Keeping only the options in it, or saving it as CSV, may help."
    )]
    TooLarge,
    #[error("There is no option to import.")]
    NoOptions,
    #[error("A choice can have {max} options.", max = OptionSet::MAX_OPTIONS)]
    TooManyOptions,
    #[error("The file has {0} columns.")]
    NoSuchColumn(usize),
    /// What is wrong with the first lines that have something wrong, and how many more do.
    #[error("Some lines can't be imported.")]
    Lines { problems: Vec<LineProblem>, others: usize },
}

/// What keeps a line from being an option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineProblem {
    NoLabel { line: u64 },
    TooLong { line: u64 },
    Unreadable { line: u64 },
    SameLabel { line: u64, first: u64, label: String },
    SameValue { line: u64, first: u64, value: String },
}

impl fmt::Display for LineProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LineProblem::NoLabel { line } => write!(f, "Line {line} has a value and no label."),
            LineProblem::TooLong { line } => write!(
                f,
                "Line {line} is too long: a label or a value has {max} characters at most.",
                max = MAX_LENGTH
            ),
            LineProblem::Unreadable { line } => {
                write!(f, "Line {line} has a line break or a character that can't be shown.")
            }
            LineProblem::SameLabel { line, first, label } => {
                write!(f, "Lines {first} and {line} have the same label, `{label}`.")
            }
            LineProblem::SameValue { line, first, value } => {
                write!(f, "Lines {first} and {line} have the same value, `{value}`.")
            }
        }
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
            });
        }

        let text = decoded(bytes)?;
        let delimiter = delimiter(&text);
        let rows = records(&text, delimiter).take(rows).collect();

        Ok(Table { rows })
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
        let width = self.width();

        if columns.label >= width || columns.value.is_some_and(|value| value >= width) {
            return Err(ReadError::NoSuchColumn(width));
        }

        let cell = |cells: &'_ [String], column: usize| cells.get(column).map_or("", String::as_str).to_owned();
        let rows = self.rows.iter().skip(usize::from(columns.has_header));

        options(rows.map(|(line, cells)| {
            let value = columns.value.map(|column| cell(cells, column));

            (*line, cell(cells, columns.label), value.unwrap_or_default())
        }))
    }
}

/// The options of a list that was typed or pasted, a label to a line.
pub fn listed(text: &str) -> Result<Vec<ImportedOption>, ReadError> {
    options(
        (1..)
            .zip(text.lines())
            .map(|(line, label)| (line, label.trim().to_owned(), String::new())),
    )
}

/// The options that the lines make, each a label and a value, either of which may be blank. They
/// are held to what the form of a choice takes of those that are typed: a label or a value that
/// shows nothing is blank.
fn options(lines: impl Iterator<Item = (u64, String, String)>) -> Result<Vec<ImportedOption>, ReadError> {
    let mut options = Vec::new();
    let mut problems = Vec::new();
    let mut distinct = Distinct::default();

    for (line, label, value) in lines {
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
                    options.push(ImportedOption { label, value });

                    None
                }
            }
        };

        problems.extend(problem);

        if options.len() > OptionSet::MAX_OPTIONS {
            return Err(ReadError::TooManyOptions);
        }
    }

    if !problems.is_empty() {
        let others = problems.len().saturating_sub(MAX_PROBLEMS);
        problems.truncate(MAX_PROBLEMS);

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
            let line = record.position().map_or(0, csv::Position::line);

            (line, record.iter().map(str::to_owned).collect())
        })
}
