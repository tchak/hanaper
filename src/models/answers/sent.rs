use std::str::FromStr;

use laravel::lang;
use laravel::str::Uuid;
use laravel::time::civil;
use laravel::validation::invalid;
use serde_json::Value;

use super::Answer;
use crate::models::schema::{ChoiceOption, ChoiceOptions, Node, NodeId, NodeKind, OptionId};
use crate::models::{OptionSet, RowId};
use crate::text;

/// Where an editor writes the answer to a field: `r574`, or `r574:<row>` for a field in a
/// repetition, the row named by its id or by its lid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldKey {
    pub node: NodeId,
    pub row: Option<RowRef>,
}

/// A row as an editor names it: by its id, or by the lid their client made for it, until it is
/// told the id. An id has no dash, and a lid has some.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowRef {
    Id(RowId),
    Lid(Uuid),
}

/// A key or a row that is named the way neither is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{}", lang::get!("This names no field or row."))]
pub struct Unnamed;

impl FromStr for FieldKey {
    type Err = Unnamed;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        let (node, row) = match written.split_once(':') {
            Some((node, row)) => (node, Some(row.parse()?)),
            None => (written, None),
        };

        match is_id(node) {
            true => Ok(FieldKey {
                node: NodeId::from(node.to_owned()),
                row,
            }),
            false => Err(Unnamed),
        }
    }
}

impl FromStr for RowRef {
    type Err = Unnamed;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        match written.contains('-') {
            true => written.parse().map(RowRef::Lid).map_err(|_| Unnamed),
            false if is_id(written) => Ok(RowRef::Id(RowId::from(written.to_owned()))),
            false => Err(Unnamed),
        }
    }
}

impl Answer {
    /// What an editor sent for the field, as an answer of the type the node has, counted in its
    /// unit: a text, a number, `true` or `false`, a date as `2024-05-10`, a date and a time as
    /// `2024-05-10T14:30`, the id of an option, or a list of them. Nothing, an empty text and an
    /// empty list clear it. Only what makes it an answer of the node is checked: a draft may be
    /// left incomplete, and the rest is for its merge to check.
    pub async fn sent(node: &Node, sent: Option<Value>) -> laravel::Result<Answer> {
        let sent = sent.filter(|sent| !matches!(sent, Value::Null));

        Ok(match &node.attributes.kind {
            NodeKind::Text { max_length, .. } => {
                let value = text(sent, *max_length)?;

                if value.as_deref().is_some_and(text::breaks_the_line) {
                    invalid!(value => lang::get!("A line of text can't break or hold characters that can't be shown."));
                }

                Answer::Text { value }
            }
            NodeKind::TextLong { max_length, .. } => Answer::TextLong {
                value: text(sent, *max_length)?,
            },
            NodeKind::Integer { unit, .. } => {
                let value = sent.map(|sent| sent.as_i64().filter(|number| NodeKind::is_in_range(*number as f64)));

                if let Some(None) = value {
                    invalid!(value => lang::get!("The answer has to be a whole number."));
                }

                Answer::Integer {
                    unit: *unit,
                    value: value.flatten(),
                }
            }
            NodeKind::Float { unit, .. } => {
                let value = sent.map(|sent| {
                    sent.as_f64()
                        .filter(|number| NodeKind::is_in_range(*number) && NodeKind::keeps_decimals(*number))
                });

                if let Some(None) = value {
                    invalid!(value => lang::get!("The answer has to be a number, of 3 decimals at most."));
                }

                Answer::Float {
                    unit: *unit,
                    value: value.flatten(),
                }
            }
            NodeKind::Date { .. } => {
                let value = sent.map(|sent| {
                    sent.as_str()
                        .and_then(|written| written.parse::<civil::Date>().ok())
                        .filter(|date| NodeKind::is_date_in_range(*date))
                });

                if let Some(None) = value {
                    invalid!(value => lang::get!("The answer has to be a date, written as 2024-05-10."));
                }

                Answer::Date { value: value.flatten() }
            }
            NodeKind::DateTime { .. } => {
                let value = sent.map(|sent| {
                    sent.as_str()
                        .and_then(|written| written.parse::<civil::DateTime>().ok())
                        .filter(|moment| moment.second() == 0 && moment.subsec_nanosecond() == 0)
                        .filter(|moment| NodeKind::is_date_in_range(moment.date()))
                });

                if let Some(None) = value {
                    invalid!(value => lang::get!("The answer has to be a date and a time, written as 2024-05-10T14:30."));
                }

                Answer::DateTime { value: value.flatten() }
            }
            NodeKind::Boolean { .. } => {
                let value = sent.map(|sent| sent.as_bool());

                if let Some(None) = value {
                    invalid!(value => lang::get!("The answer has to be true or false."));
                }

                Answer::Boolean { value: value.flatten() }
            }
            NodeKind::Choice { options, .. } => {
                let value = match sent {
                    None => None,
                    Some(Value::String(id)) => Some(picked(options, vec![OptionId::from(id)]).await?.remove(0)),
                    Some(_) => invalid!(value => lang::get!("The answer has to be the id of one of the options.")),
                };

                Answer::Choice { value }
            }
            NodeKind::ChoiceList { options, .. } => {
                let ids: Option<Vec<OptionId>> = match sent {
                    None => None,
                    Some(Value::Array(ids)) => ids
                        .into_iter()
                        .map(|id| match id {
                            Value::String(id) => Some(OptionId::from(id)),
                            _ => None,
                        })
                        .collect(),
                    Some(_) => None,
                };
                let Some(ids) = ids else {
                    invalid!(value => lang::get!("The answer has to be a list of the ids of some of the options."));
                };

                Answer::ChoiceList {
                    value: match ids.is_empty() {
                        true => None,
                        false => Some(picked(options, ids).await?),
                    },
                }
            }
            NodeKind::Page
            | NodeKind::Section
            | NodeKind::Repetition
            | NodeKind::FieldSet
            | NodeKind::Notice { .. } => {
                return Err(laravel::abort_with(404, lang::get!("This is not a field.")));
            }
        })
    }
}

/// A text that is at most as long as the field takes, if anything was sent.
fn text(sent: Option<Value>, max_length: Option<u32>) -> laravel::Result<Option<String>> {
    let max_length = max_length.unwrap_or(NodeKind::MAX_TEXT_LENGTH);

    let value = match sent {
        None => return Ok(None),
        Some(Value::String(text)) => text,
        Some(_) => invalid!(value => lang::get!("The answer has to be a text.")),
    };

    if value.chars().count() > max_length as usize {
        invalid!(value => lang::choice!(max_length, "The answer can be :count character long.", "The answer can be :count characters long."));
    }

    Ok(Some(value).filter(|text| !text.is_empty()))
}

/// The options of the choice that have the ids, as they are when they are picked: an option
/// keeps its label and its value as they were then. Each of the ids has to be one of them, once:
/// a choice has each of its options once, so an id that is none of them or that is sent twice
/// leaves fewer options than ids.
async fn picked(options: &ChoiceOptions, ids: Vec<OptionId>) -> laravel::Result<Vec<ChoiceOption>> {
    let options = OptionSet::among(options, &ids).await?;

    if options.len() != ids.len() {
        invalid!(value => lang::get!("The answer has to be among the options of the field, each of them once."));
    }

    Ok(options)
}

/// Whether the text is written the way an id is: letters and digits, one at least.
fn is_id(written: &str) -> bool {
    !written.is_empty() && written.len() <= 16 && written.chars().all(|character| character.is_ascii_alphanumeric())
}
