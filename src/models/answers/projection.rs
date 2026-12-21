use laravel::time::civil;
use serde::{Deserialize, Serialize};

use super::Answer;
use crate::models::Schema;
use crate::models::schema::condition::Value;
use crate::models::schema::{ChoiceOption, Node, NodeType, Unit};

/// An answer as a revision shows it: in the type its node has there, and a number counted in
/// the node's unit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Shown {
    Text(String),
    Integer(i64),
    Float(f64),
    Date(civil::Date),
    #[serde(rename = "datetime")]
    DateTime(civil::DateTime),
    Boolean(bool),
    Choice(ChoiceOption),
    ChoiceList(Vec<ChoiceOption>),
}

impl Answer {
    /// The answer as the node shows it, cast from the type it was written as along what
    /// `NodeType::can_become` allows, and counted in the node's unit. It never writes: the cast
    /// is made each time the answer is read. None for a field that was cleared, and for a node
    /// that is no field of a type the answer can become.
    pub fn shown_as(&self, node: &Node) -> Option<Shown> {
        let to = node.attributes.kind.node_type();

        match self {
            Answer::Text { value } | Answer::TextLong { value } => {
                let text = value.clone()?;

                is_text(to).then_some(Shown::Text(text))
            }
            Answer::Integer { unit, value } => {
                let number = (*value)?;

                match to {
                    NodeType::Integer if units(*unit, node).is_none_or(|(from, to)| from == to) => {
                        Some(Shown::Integer(number))
                    }
                    _ => shown_number(number as f64, *unit, node),
                }
            }
            Answer::Float { unit, value } => shown_number((*value)?, *unit, node),
            Answer::Date { value } => {
                let date = (*value)?;

                match to {
                    NodeType::Date => Some(Shown::Date(date)),
                    NodeType::DateTime => Some(Shown::DateTime(date.to_datetime(civil::Time::midnight()))),
                    to if is_text(to) => Some(Shown::Text(date.strftime(DATE).to_string())),
                    _ => None,
                }
            }
            Answer::DateTime { value } => {
                let moment = (*value)?;

                match to {
                    NodeType::DateTime => Some(Shown::DateTime(moment)),
                    NodeType::Date => Some(Shown::Date(moment.date())),
                    to if is_text(to) => Some(Shown::Text(moment.strftime(DATE_TIME).to_string())),
                    _ => None,
                }
            }
            Answer::Boolean { value } => {
                let boolean = (*value)?;

                match to {
                    NodeType::Boolean => Some(Shown::Boolean(boolean)),
                    to if is_text(to) => Some(Shown::Text(if boolean { "Yes" } else { "No" }.to_owned())),
                    _ => None,
                }
            }
            Answer::Choice { value } => {
                let option = value.clone()?;

                match to {
                    NodeType::Choice => Some(Shown::Choice(option)),
                    NodeType::ChoiceList => Some(Shown::ChoiceList(vec![option])),
                    to if is_text(to) => Some(Shown::Text(option.label)),
                    _ => None,
                }
            }
            Answer::ChoiceList { value } => {
                let options = value.clone()?;

                match to {
                    NodeType::ChoiceList => Some(Shown::ChoiceList(options)),
                    // Only the first of the options can stay.
                    NodeType::Choice => options.into_iter().next().map(Shown::Choice),
                    to if is_text(to) => {
                        let labels: Vec<_> = options.into_iter().map(|option| option.label).collect();

                        Some(Shown::Text(labels.join(", ")))
                    }
                    _ => None,
                }
            }
        }
    }
}

impl Answer {
    /// Whether the node shows all that the answer says. It doesn't when it only has the first of
    /// several options, the day of a moment or a number rounded, nor when it shows as text what
    /// was no text.
    pub fn is_shown_whole_by(&self, node: &Node) -> bool {
        let to = node.attributes.kind.node_type();

        match self {
            Answer::Text { value } | Answer::TextLong { value } => value.is_none() || is_text(to),
            Answer::Integer { unit, value } => value.is_none_or(|number| is_counted_whole(number as f64, *unit, node)),
            Answer::Float { unit, value } => value.is_none_or(|number| is_counted_whole(number, *unit, node)),
            Answer::Date { value } => value.is_none() || matches!(to, NodeType::Date | NodeType::DateTime),
            Answer::DateTime { value } => value.is_none_or(|moment| match to {
                NodeType::DateTime => true,
                NodeType::Date => moment.time() == civil::Time::midnight(),
                _ => false,
            }),
            Answer::Boolean { value } => value.is_none() || to == NodeType::Boolean,
            Answer::Choice { value } => value.is_none() || matches!(to, NodeType::Choice | NodeType::ChoiceList),
            Answer::ChoiceList { value } => value.as_ref().is_none_or(|options| match to {
                NodeType::ChoiceList => true,
                NodeType::Choice => options.len() <= 1,
                _ => false,
            }),
        }
    }
}

impl Shown {
    /// The answer as it is read once the application is submitted, as `writtenAnswer` in
    /// components/application/summary.ts writes it: a number in the unit of its field, a date as
    /// it was written, the labels of the options in their order. None for a blank text, and for
    /// a list with no option.
    pub fn written(&self, unit: Option<Unit>) -> Option<String> {
        match self {
            Shown::Text(text) => (!text.trim().is_empty()).then(|| text.clone()),
            Shown::Integer(number) => Some(quantity(*number as f64, unit)),
            Shown::Float(number) => Some(quantity(*number, unit)),
            Shown::Date(date) => Some(date.strftime(DATE).to_string()),
            Shown::DateTime(moment) => Some(moment.strftime(DATE_TIME).to_string()),
            Shown::Boolean(boolean) => Some(if *boolean { "Yes" } else { "No" }.to_owned()),
            Shown::Choice(option) => Some(option.label.clone()),
            Shown::ChoiceList(options) => {
                let labels: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();

                match labels.split_last() {
                    None => None,
                    Some((last, [])) => Some((*last).to_owned()),
                    Some((last, others)) => Some(format!("{} and {last}", others.join(", "))),
                }
            }
        }
    }
}

impl From<&Shown> for Value {
    fn from(shown: &Shown) -> Self {
        match shown {
            Shown::Text(text) => Value::Text(text.clone()),
            Shown::Integer(number) => Value::Number(*number as f64),
            Shown::Float(number) => Value::Number(*number),
            Shown::Date(date) => Value::Date(*date),
            Shown::DateTime(moment) => Value::DateTime(*moment),
            Shown::Boolean(boolean) => Value::Boolean(*boolean),
            Shown::Choice(option) => Value::Choice(option.id.clone()),
            Shown::ChoiceList(options) => Value::Choices(options.iter().map(|option| option.id.clone()).collect()),
        }
    }
}

fn is_text(to: NodeType) -> bool {
    matches!(to, NodeType::Text | NodeType::TextLong)
}

/// A number, counted in the node's unit. A text shows it as it was written, in the unit it was
/// written in.
fn shown_number(number: f64, unit: Option<Unit>, node: &Node) -> Option<Shown> {
    match node.attributes.kind.node_type() {
        NodeType::Integer => Some(Shown::Integer(counted(number, unit, node, 0) as i64)),
        NodeType::Float => Some(Shown::Float(counted(number, unit, node, Schema::MAX_DECIMALS))),
        to if is_text(to) => Some(Shown::Text(quantity(number, unit.or(node.first_unit)))),
        _ => None,
    }
}

/// The number in the node's unit, rounded once to so many decimals. It is worked out in whole
/// numbers, as `Unit::count_in` does.
fn counted(number: f64, unit: Option<Unit>, node: &Node, decimals: usize) -> f64 {
    let power = |decimals: usize| 10_i128.pow(decimals as u32);
    let (from, to) = units(unit, node).map_or((1, 1), |(from, to)| (from.ratio(), to.ratio()));

    let thousandths = (number.fract() * power(Schema::MAX_DECIMALS) as f64).round() as i128;
    let counted = (number.trunc() as i128 * power(Schema::MAX_DECIMALS) + thousandths) * i128::from(from);
    // What the last of the decimals is worth.
    let step = i128::from(to) * power(Schema::MAX_DECIMALS - decimals);
    let steps = (counted.abs() * 2 + step) / (step * 2) * counted.signum();

    steps as f64 / power(decimals) as f64
}

/// Whether the node counts the number exactly, in its unit and with the decimals it keeps.
fn is_counted_whole(number: f64, unit: Option<Unit>, node: &Node) -> bool {
    let decimals = match node.attributes.kind.node_type() {
        NodeType::Integer => 0,
        NodeType::Float => Schema::MAX_DECIMALS,
        _ => return false,
    };

    match units(unit, node) {
        Some((from, to)) => from
            .count_in(number, to, decimals)
            .is_some_and(|(below, above)| below == above),
        None => decimals > 0 || number.fract() == 0.0,
    }
}

/// The unit the answer was written in and that of the node, when one converts to the other. An
/// answer written without a unit is counted in the first the node was published with.
fn units(unit: Option<Unit>, node: &Node) -> Option<(Unit, Unit)> {
    let (from, to) = (unit.or(node.first_unit)?, node.attributes.kind.unit()?);

    from.converts_to(to).then_some((from, to))
}

// A cast to text is written in en-GB, the source locale, the way the frontend writes the same
// value: see `quantity` in components/schema/units.ts and `dateAsWritten` in
// components/schema/dates.ts.

/// A date as it is read: `10 May 2024`. September is `Sep`, where the frontend follows the
/// locale to `Sept`.
pub(super) const DATE: &str = "%-d %b %Y";
pub(super) const DATE_TIME: &str = "%-d %b %Y, %H:%M";

/// A number counted in its unit when it has one: `12,000 km`, `3 hours`, `50%`.
pub(super) fn quantity(number: f64, unit: Option<Unit>) -> String {
    let written = grouped(number);
    let spelled = |word: &str| match number == 1.0 {
        true => format!("{written} {word}"),
        false => format!("{written} {word}s"),
    };
    let symbol = match unit {
        None => return written,
        Some(Unit::Millimetre) => "mm",
        Some(Unit::Centimetre) => "cm",
        Some(Unit::Metre) => "m",
        Some(Unit::Kilometre) => "km",
        Some(Unit::Gram) => "g",
        Some(Unit::Kilogram) => "kg",
        Some(Unit::Tonne) => "t",
        Some(Unit::SquareMetre) => "m²",
        Some(Unit::Hectare) => "ha",
        Some(Unit::SquareKilometre) => "km²",
        Some(Unit::Litre) => "L",
        Some(Unit::CubicMetre) => "m³",
        Some(Unit::Minute) => return spelled("minute"),
        Some(Unit::Hour) => return spelled("hour"),
        Some(Unit::Day) => return spelled("day"),
        Some(Unit::Week) => return spelled("week"),
        Some(Unit::Month) => return spelled("month"),
        Some(Unit::Year) => return spelled("year"),
        Some(Unit::Percent) => return format!("{written}%"),
    };

    // A symbol is set apart from its number by a space that doesn't break.
    format!("{written}\u{a0}{symbol}")
}

/// A number with its thousands grouped, and its decimals as far as a number keeps them:
/// `-1,234,567.125`.
fn grouped(number: f64) -> String {
    let rounded = format!("{:.*}", Schema::MAX_DECIMALS, number.abs());
    let (whole, decimals) = rounded.split_once('.').unwrap_or((&rounded, ""));
    let decimals = decimals.trim_end_matches('0');

    let mut written = String::new();

    if number < 0.0 && (whole != "0" || !decimals.is_empty()) {
        written.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            written.push(',');
        }
        written.push(digit);
    }
    if !decimals.is_empty() {
        written.push('.');
        written.push_str(decimals);
    }

    written
}
