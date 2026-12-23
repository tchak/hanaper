//! What the answers to a form have to be once they are merged: the writes check only that an
//! answer is one of its field, and leave the rest to the merge. The form checks the same, by the
//! vectors of `tests/fixtures/validation.json`, to tell which pages are complete.

use std::collections::{HashMap, HashSet};

use laravel::lang;
use laravel::time::civil;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};

use super::Form;
use super::projection::quantity;
use crate::language::Language;
use crate::models::schema::condition::Value;
use crate::models::schema::{Answered, Audience, Hidden, Node, NodeId, NodeKind, Unit};
use crate::models::{RowId, Schema};

/// What the schema asks of an answer, named as the attribute of the field that asks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Requirement {
    /// An answer, and a switch that is on.
    Required,
    /// No more characters than the field takes.
    MaxLength,
    /// A number that is zero or more.
    Positive,
    /// A number or a date that is no less than the field's `min`.
    Min,
    /// A number or a date that is no more than the field's `max`.
    Max,
    /// A date that is not after today, or a moment that is not after now.
    Past,
}

/// A requirement a field doesn't meet, in its row for a field in a repetition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmet {
    pub field: NodeId,
    pub row: Option<RowId>,
    pub requirement: Requirement,
}

/// What the fields for the audience that the answers show don't meet, in the order of the schema,
/// each field in the rows of its repetition in their order. Each is checked on its answer as the
/// schema shows it, cast to the field's type and counted in its unit, as its bounds are. `now` is the time it is where the day is the furthest
/// along (`Schema::latest_now`): the dates are civil, so none is in the future until it is
/// everywhere. What the answers hide asks for nothing.
pub fn unmet(
    schema: &Schema,
    audience: Audience,
    answers: &impl Answered,
    hidden: &Hidden,
    now: civil::DateTime,
) -> Vec<Unmet> {
    let mut unmet = Vec::new();

    for place in schema.placed() {
        let node = place.node;

        if !node.attributes.kind.is_field() || node.attributes.audience != audience {
            continue;
        }

        let rows: Vec<Option<&RowId>> = match place.repetition {
            Some(repetition) => answers.rows(repetition).iter().map(Some).collect(),
            None => vec![None],
        };

        for row in rows.into_iter().filter(|row| !hidden.contains(&node.id, *row)) {
            if let Some(requirement) = unmet_by(&node.attributes.kind, answers.value(&node.id, row), now) {
                unmet.push(Unmet {
                    field: node.id.clone(),
                    row: row.cloned(),
                    requirement,
                });
            }
        }
    }

    unmet
}

/// Refuses a form whose answers to the fields for everyone don't meet what the schema asks of
/// them, as `unmet` tells it, at the moment `now`.
pub fn check(schema: &Schema, form: &Form, now: civil::DateTime) -> laravel::Result<()> {
    refuse(schema, unmet(schema, Audience::Everyone, form, form.hidden(), now))
}

/// Refuses the answers to the fields for the reviewers only that were changed, as `check` does
/// those for everyone, but for the ones left blank: it is the decision that asks for them.
pub fn check_review(
    schema: &Schema,
    form: &Form,
    changed: &HashSet<(&NodeId, Option<&RowId>)>,
    now: civil::DateTime,
) -> laravel::Result<()> {
    let mut unmet = unmet(schema, Audience::Reviewers, form, form.hidden(), now);
    unmet.retain(|unmet| {
        unmet.requirement != Requirement::Required && changed.contains(&(&unmet.field, unmet.row.as_ref()))
    });

    refuse(schema, unmet)
}

/// Whether a field for the reviewers only that has to be answered isn't, which an application
/// can't be decided on without.
pub fn lacks_review(schema: &Schema, form: &Form, now: civil::DateTime) -> bool {
    unmet(schema, Audience::Reviewers, form, form.hidden(), now)
        .iter()
        .any(|unmet| unmet.requirement == Requirement::Required)
}

/// A field is refused once, by its id, however many of its rows it applies to:
/// what is refused goes by the fields of the form, never by its rows. The form tells the rows
/// itself, by the same rules.
fn refuse(schema: &Schema, unmet: Vec<Unmet>) -> laravel::Result<()> {
    let placed = schema.placed();
    let fields: HashMap<&NodeId, &Node> = placed.iter().map(|place| (&place.node.id, place.node)).collect();
    let mut refused = HashSet::new();
    let mut errors = InvalidInput::new();

    for unmet in unmet {
        if refused.insert(unmet.field.clone()) {
            errors.add(unmet.field.to_string(), unmet.requirement.message(fields[&unmet.field]));
        }
    }

    match errors.is_empty() {
        true => Ok(()),
        false => Err(errors.into()),
    }
}

impl Requirement {
    /// Why the answer to the field is refused, as the field asks it.
    pub fn message(self, field: &Node) -> String {
        let kind = &field.attributes.kind;

        match (self, kind) {
            (Requirement::Required, NodeKind::Boolean { .. }) => lang::get!("This has to be switched on."),
            (Requirement::Required, _) => lang::get!("This field has to be answered."),
            (
                Requirement::MaxLength,
                NodeKind::Text {
                    max_length: Some(max_length),
                    ..
                }
                | NodeKind::TextLong {
                    max_length: Some(max_length),
                    ..
                },
            ) => lang::choice!(
                max_length,
                "The answer can be :count character long.",
                "The answer can be :count characters long."
            ),
            (Requirement::MaxLength, _) => lang::get!("The answer is too long."),
            (Requirement::Positive, _) => lang::get!("The answer can't be negative."),
            (Requirement::Min, _) => match bound(kind, Bound::Min) {
                Some(Written::Number(min)) => lang::get!("The answer can't be less than :min.", min = min),
                Some(Written::Date(min)) => lang::get!("The date can't be before :min.", min = min),
                None => lang::get!("The answer is too small."),
            },
            (Requirement::Max, _) => match bound(kind, Bound::Max) {
                Some(Written::Number(max)) => lang::get!("The answer can't be more than :max.", max = max),
                Some(Written::Date(max)) => lang::get!("The date can't be after :max.", max = max),
                None => lang::get!("The answer is too large."),
            },
            (Requirement::Past, NodeKind::DateTime { .. }) => lang::get!("The date and time can't be in the future."),
            (Requirement::Past, _) => lang::get!("The date can't be after today."),
        }
    }
}

/// The first requirement of the field that the answer doesn't meet. A boolean answers only once
/// it is on, and a text only once it holds more than spaces.
fn unmet_by(kind: &NodeKind, value: Option<Value>, now: civil::DateTime) -> Option<Requirement> {
    let value = value.filter(|value| !value.is_blank() && *value != Value::Boolean(false));

    let Some(value) = value else {
        return kind.is_required().then_some(Requirement::Required);
    };

    match (kind, value) {
        (NodeKind::Text { max_length, .. } | NodeKind::TextLong { max_length, .. }, Value::Text(text)) => {
            let is_too_long = max_length.is_some_and(|max_length| text.chars().count() > max_length as usize);

            is_too_long.then_some(Requirement::MaxLength)
        }
        (NodeKind::Integer { positive, min, max, .. }, Value::Number(number)) => {
            ranged(*positive, min.map(|min| min as f64), max.map(|max| max as f64), number)
        }
        (NodeKind::Float { positive, min, max, .. }, Value::Number(number)) => ranged(*positive, *min, *max, number),
        (NodeKind::Date { past, min, max, .. }, Value::Date(date)) => {
            dated(*past && date > now.date(), *min, *max, date)
        }
        (NodeKind::DateTime { past, min, max, .. }, Value::DateTime(moment)) => {
            dated(*past && moment > now, *min, *max, moment)
        }
        _ => None,
    }
}

fn ranged(positive: bool, min: Option<f64>, max: Option<f64>, number: f64) -> Option<Requirement> {
    if positive && number < 0.0 {
        Some(Requirement::Positive)
    } else if min.is_some_and(|min| number < min) {
        Some(Requirement::Min)
    } else if max.is_some_and(|max| number > max) {
        Some(Requirement::Max)
    } else {
        None
    }
}

fn dated<T: PartialOrd>(is_in_the_future: bool, min: Option<T>, max: Option<T>, moment: T) -> Option<Requirement> {
    if is_in_the_future {
        Some(Requirement::Past)
    } else if min.is_some_and(|min| moment < min) {
        Some(Requirement::Min)
    } else if max.is_some_and(|max| moment > max) {
        Some(Requirement::Max)
    } else {
        None
    }
}

#[derive(Clone, Copy)]
enum Bound {
    Min,
    Max,
}

impl Bound {
    fn of<T>(self, min: T, max: T) -> T {
        match self {
            Bound::Min => min,
            Bound::Max => max,
        }
    }
}

enum Written {
    Number(String),
    Date(String),
}

/// A bound of the field, written as its answers are: a number with its unit, a date as it is read.
fn bound(kind: &NodeKind, which: Bound) -> Option<Written> {
    let language = Language::current();
    let number = |number: f64, unit: Option<Unit>| Written::Number(quantity(number, unit, &language));

    match kind {
        NodeKind::Integer { min, max, unit, .. } => which.of(*min, *max).map(|bound| number(bound as f64, *unit)),
        NodeKind::Float { min, max, unit, .. } => which.of(*min, *max).map(|bound| number(bound, *unit)),
        NodeKind::Date { min, max, .. } => which.of(*min, *max).map(|date| Written::Date(language.date(date))),
        NodeKind::DateTime { min, max, .. } => which
            .of(*min, *max)
            .map(|moment| Written::Date(language.date_time(moment))),
        _ => None,
    }
}
