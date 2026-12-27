use laravel::lang;
use laravel::time::civil;

use super::condition::Value;
use super::{NodeKind, NodeType, Schema};
use crate::text;

/// How long a cell is at most for a field to be filled in from it.
pub const MAX_CELL: usize = 1_000;

/// Why a field can't be filled in from a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CellError {
    #[error("{}", lang::choice!(.0, "This can be :count character long at most.", "This can be :count characters long at most."))]
    TooLong(usize),
    #[error("{}", lang::get!("This has to be a whole number, between -:max and :max.", max = NodeKind::MAX_SAFE_INTEGER))]
    NotAnInteger,
    #[error("{}", lang::get!("This has to be a number between -:max and :max, with :decimals decimals at most.", max = NodeKind::MAX_SAFE_INTEGER, decimals = Schema::MAX_DECIMALS))]
    NotANumber,
    #[error("{}", lang::get!("This has to be a date."))]
    NotADate,
    #[error("{}", lang::get!("This has to be a date and a time."))]
    NotAMoment,
    #[error("{}", lang::get!("This has to be yes or no."))]
    NotABoolean,
    /// For a choice, whose options go by other values and labels.
    #[error("{}", lang::get!("This has to be the value or the label of one of the options of the field."))]
    NotAnOption,
    /// It has nothing to see, or something that isn't shown as it is.
    #[error("{}", lang::get!("This has to be a text, without control characters."))]
    NotAText,
}

impl NodeKind {
    /// The answer the cell of a spreadsheet gives to the field, as `NodeType::read` tells it, as
    /// long as the field takes one of that length.
    pub fn read(&self, cell: &str) -> Result<Value, CellError> {
        let max_length = match self {
            NodeKind::Text { max_length, .. } | NodeKind::TextLong { max_length, .. } => *max_length,
            _ => None,
        };
        let max_length = max_length.map_or(MAX_CELL, |max_length| MAX_CELL.min(max_length as usize));
        let is_taken = |value: &Value| match value {
            Value::Text(text) => text.chars().count() <= max_length,
            _ => true,
        };

        if let Some(value) = self.node_type().read(cell).filter(is_taken) {
            return Ok(value);
        }

        Err(match self {
            _ if cell.trim().chars().count() > max_length => CellError::TooLong(max_length),
            NodeKind::Integer { .. } => CellError::NotAnInteger,
            NodeKind::Float { .. } => CellError::NotANumber,
            NodeKind::Date { .. } => CellError::NotADate,
            NodeKind::DateTime { .. } => CellError::NotAMoment,
            NodeKind::Boolean { .. } => CellError::NotABoolean,
            _ => CellError::NotAText,
        })
    }
}

impl NodeType {
    /// Whether a field of the type can be filled in from the cell of a spreadsheet. The options of
    /// a choice are not looked up by what a cell has.
    pub fn reads_cells(self) -> bool {
        use NodeType::{Boolean, Date, DateTime, Float, Integer, Text, TextLong};

        matches!(self, Text | TextLong | Integer | Float | Date | DateTime | Boolean)
    }

    /// Whether the option of a choice can fill in a field of the type: one that reads its cell, or a
    /// choice of a single option, which the cell names an option of.
    pub fn can_be_filled_in(self) -> bool {
        self.reads_cells() || self == NodeType::Choice
    }

    /// The answer the cell of a spreadsheet gives to a field of the type: none when it is blank,
    /// too long, or not written as one. A text takes any. Days come ahead of months, and a comma
    /// is a decimal point.
    pub fn read(self, cell: &str) -> Option<Value> {
        let cell = cell.trim();

        if text::is_invisible(cell) || cell.chars().count() > MAX_CELL {
            return None;
        }

        match self {
            NodeType::Text => {
                let line = cell.split_whitespace().collect::<Vec<_>>().join(" ");

                (!text::breaks_the_line(&line)).then_some(Value::Text(line))
            }
            NodeType::TextLong => {
                let text = cell.replace('\t', " ");

                (!text.lines().any(text::breaks_the_line)).then_some(Value::Text(text))
            }
            NodeType::Integer => {
                let digits = digits(cell)?;

                number(&digits).filter(|_| !digits.contains('.'))
            }
            NodeType::Float => number(&digits(cell)?),
            NodeType::Date => match moment(cell)? {
                (date, None) => Some(Value::Date(date)),
                (date, Some(time)) => (time == civil::Time::midnight()).then_some(Value::Date(date)),
            },
            // A spreadsheet writes a moment at midnight as its date alone.
            NodeType::DateTime => {
                let (date, time) = moment(cell)?;
                let time = time.unwrap_or(civil::Time::midnight());

                Some(Value::DateTime(date.at(time.hour(), time.minute(), 0, 0)))
            }
            NodeType::Boolean => match cell.to_lowercase().as_str() {
                "true" | "yes" | "oui" | "vrai" | "1" => Some(Value::Boolean(true)),
                "false" | "no" | "non" | "faux" | "0" => Some(Value::Boolean(false)),
                _ => None,
            },
            NodeType::Page
            | NodeType::Section
            | NodeType::Repetition
            | NodeType::FieldSet
            | NodeType::Notice
            | NodeType::Choice
            | NodeType::ChoiceList => None,
        }
    }
}

impl Value {
    /// The value as a cell has it, the way `NodeType::read` reads it back. None for the options of a
    /// choice, which no cell has.
    pub(super) fn written(&self) -> Option<String> {
        match self {
            Value::Text(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Boolean(boolean) => Some(boolean.to_string()),
            Value::Date(date) => Some(date.to_string()),
            Value::DateTime(moment) => Some(moment.to_string()),
            Value::Choice(_) | Value::Choices(_) => None,
        }
    }
}

/// A number the way it is read back, without the spaces that part its thousands: `-1234.5` for
/// `-1 234,5`. None for what is written in any other way.
fn digits(cell: &str) -> Option<String> {
    let (sign, number) = match cell.strip_prefix(['-', '\u{2212}']) {
        Some(number) => ("-", number),
        None => ("", cell.strip_prefix('+').unwrap_or(cell)),
    };
    let (whole, decimals) = match number.split_once([',', '.']) {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (number, None),
    };
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|character| character.is_ascii_digit());

    let groups: Vec<&str> = whole.split(char::is_whitespace).collect();
    let is_grouped = groups.len() == 1 || (groups[0].len() <= 3 && groups[1..].iter().all(|group| group.len() == 3));

    if !is_grouped || !groups.iter().copied().all(is_digits) || !decimals.is_none_or(is_digits) {
        return None;
    }

    let whole = groups.concat();

    Some(match decimals {
        Some(decimals) => format!("{sign}{whole}.{decimals}"),
        None => format!("{sign}{whole}"),
    })
}

fn number(digits: &str) -> Option<Value> {
    let number: f64 = digits.parse().ok()?;

    (NodeKind::is_in_range(number) && NodeKind::keeps_decimals(number)).then_some(Value::Number(number))
}

/// A date, with its time when it has one: `2026-12-16`, `16/12/2026` or `16/12/2026 14:30`.
fn moment(cell: &str) -> Option<(civil::Date, Option<civil::Time>)> {
    let (written, time) = match cell.split_once(|character: char| character == 'T' || character.is_whitespace()) {
        Some((written, time)) => (written, Some(time_of_day(time.trim())?)),
        None => (cell, None),
    };
    let separator = written.chars().find(|character| !character.is_ascii_digit())?;

    if !matches!(separator, '-' | '/' | '.') {
        return None;
    }

    let parts: Vec<&str> = written.split(separator).collect();
    let [first, month, last] = parts[..] else {
        return None;
    };
    let (year, day) = match first.len() {
        4 if separator == '-' => (first, last),
        _ => (last, first),
    };

    if year.len() != 4 {
        return None;
    }

    let date = civil::Date::new(number_of(year)?, number_of(month)?, number_of(day)?).ok()?;

    NodeKind::is_date_in_range(date).then_some((date, time))
}

fn time_of_day(written: &str) -> Option<civil::Time> {
    let parts: Vec<&str> = written.split(':').collect();
    let (hour, minute, second) = match parts[..] {
        [hour, minute] => (hour, minute, "00"),
        [hour, minute, second] => (hour, minute, second),
        _ => return None,
    };

    if minute.len() != 2 || second.len() != 2 {
        return None;
    }

    civil::Time::new(number_of(hour)?, number_of(minute)?, number_of(second)?, 0).ok()
}

/// A part of a date or of a time, which has nothing but digits.
fn number_of<T: std::str::FromStr>(part: &str) -> Option<T> {
    let is_digits = part.bytes().all(|character| character.is_ascii_digit());

    part.parse().ok().filter(|_| is_digits)
}
