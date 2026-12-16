pub mod position;

use std::str::FromStr;

use laravel::prelude::*;
use laravel::time::tz;
use laravel::validation::{InvalidInput, Sometimes, invalid};
use serde::Deserialize;

use crate::http::handlers::repositories::schema;
use crate::http::{Notice, SingleLine};
use crate::models::schema::{
    Audience, Children, ChoiceOption, ChoiceOptions, Condition, NodeAttributes, NodeId, NodeKind, NodeType,
    NoticeLevel, OptionId, Position, SchemaError, Unit,
};
use crate::models::{Repository, User};
use crate::policies::RepositoryPolicy;

/// A node as its form sends it: what every node has, and what its type takes of the rest.
#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct NodeInput {
    #[validate(required, max_length(200), SingleLine)]
    label: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    /// Left out, a new node is for everyone, and one that is updated stays for whom it was.
    audience: Option<Audience>,
    kind: NodeType,
    required: Option<bool>,
    #[validate(min_value(1), label = "maximum length")]
    max_length: Option<u32>,
    #[validate(label = "minimum")]
    min: Option<f64>,
    #[validate(label = "maximum")]
    max: Option<f64>,
    /// What a number is counted in, if anything.
    unit: Option<Unit>,
    /// The bounds of a date, or of a date and a time: `2024-05-10`, or `2024-05-10T14:30`.
    #[validate(max_length(40), label = "earliest date")]
    earliest: Option<String>,
    #[validate(max_length(40), label = "latest date")]
    latest: Option<String>,
    past: Option<bool>,
    level: Option<NoticeLevel>,
    options: Option<Vec<OptionInput>>,
    /// When the node is shown, the way a condition is written: `[">=", "node:jqbms", 18]`. Sent
    /// as `null`, the node is always shown. Left out, a node that is updated keeps the one it has.
    condition: Sometimes<Option<serde_json::Value>>,
}

#[laravel::input]
pub struct OptionInput {
    /// Left out for a new option.
    id: Option<OptionId>,
    // Named without their place in the list: a message is shown under the field of its option.
    #[validate(required, max_length(200), SingleLine, label = "label")]
    label: String,
    #[validate(max_length(200), SingleLine, label = "value")]
    value: Option<String>,
}

/// Where a new node goes: first in its parent, or right after one of the parent's nodes.
#[laravel::query]
pub struct Place {
    /// None for the top of the schema.
    parent: Option<NodeId>,
    after: Option<NodeId>,
}

/// The node as the form that changes it saw it.
#[laravel::query]
pub struct Seen {
    /// How many times the node had been changed when its form was opened.
    edits: u32,
}

#[derive(Deserialize)]
pub struct NodeParams {
    node: NodeId,
}

#[laravel::query]
pub struct Removal {
    /// What becomes of the nodes the removed one holds.
    children: Option<Children>,
}

pub async fn store(
    repository: Repository,
    Query(place): Query<Place>,
    Valid(input): Valid<NodeInput>,
) -> laravel::Result<Redirect> {
    let node_type = input.kind;
    let attributes = input.into_attributes()?;
    let position = Position {
        parent: place.parent,
        after: place.after,
    };

    repository
        .edit_schema(|schema| schema.add_node(attributes, position))
        .await
        .map_err(|error| for_the_form(error, node_type))?;

    Notice::NodeAdded.flash()?;

    Ok(redirect!(schema::show, &repository))
}

pub async fn update(
    repository: Repository,
    Params(params): Params<NodeParams>,
    Query(seen): Query<Seen>,
    Valid(input): Valid<NodeInput>,
) -> laravel::Result<Redirect> {
    let audience = input.audience;
    let keeps_condition = input.condition.is_missing();
    let node_type = input.kind;
    let mut attributes = input.into_attributes()?;

    let incomplete = repository
        .edit_schema_against_published(|schema, published| {
            schema.check_edits(&params.node, seen.edits)?;

            if let Some(node) = schema.node(&params.node) {
                if audience.is_none() {
                    attributes.audience = node.attributes.audience;
                }

                if keeps_condition {
                    attributes.condition = node.attributes.condition.clone();
                }
            }

            schema.update_node(&params.node, attributes, published)
        })
        .await
        .map_err(|error| for_the_form(error, node_type))?;

    match incomplete.is_empty() {
        true => Notice::NodeUpdated.flash()?,
        false => Notice::NodeUpdatedConditionsIncomplete.flash()?,
    }

    Ok(redirect!(schema::show, &repository))
}

pub async fn destroy(
    user: Authenticated<User>,
    repository: Repository,
    Params(params): Params<NodeParams>,
    Query(removal): Query<Removal>,
) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let children = removal.children.unwrap_or_default();

    let (_, incomplete) = repository
        .edit_schema(|schema| schema.remove_node(&params.node, children))
        .await?;

    match incomplete.is_empty() {
        true => Notice::NodeRemoved.flash()?,
        false => Notice::NodeRemovedConditionsIncomplete.flash()?,
    }

    Ok(redirect!(schema::show, &repository))
}

impl NodeInput {
    fn into_attributes(self) -> laravel::Result<NodeAttributes> {
        let required = self.required.unwrap_or(false);

        let kind = match self.kind {
            NodeType::Section => NodeKind::Section,
            NodeType::Repetition => NodeKind::Repetition,
            NodeType::Notice => NodeKind::Notice {
                level: self.level.unwrap_or_default(),
            },
            NodeType::Text => NodeKind::Text {
                required,
                max_length: self.max_length,
            },
            NodeType::TextLong => NodeKind::TextLong {
                required,
                max_length: self.max_length,
            },
            NodeType::Integer => NodeKind::Integer {
                required,
                min: whole("min", self.min)?,
                max: whole("max", self.max)?,
                unit: self.unit,
            },
            NodeType::Float => NodeKind::Float {
                required,
                min: decimal("min", self.min)?,
                max: decimal("max", self.max)?,
                unit: self.unit,
            },
            NodeType::Date => NodeKind::Date {
                required,
                past: self.past.unwrap_or(false),
                min: written("earliest", self.earliest, "This has to be a date.")?,
                max: written("latest", self.latest, "This has to be a date.")?,
            },
            NodeType::DateTime => NodeKind::DateTime {
                required,
                past: self.past.unwrap_or(false),
                min: written("earliest", self.earliest, "This has to be a date and a time.")?,
                max: written("latest", self.latest, "This has to be a date and a time.")?,
            },
            NodeType::Boolean => NodeKind::Boolean { required },
            NodeType::Choice => NodeKind::Choice {
                required,
                options: inline(self.options),
            },
            NodeType::ChoiceList => NodeKind::ChoiceList {
                required,
                options: inline(self.options),
            },
        };

        check_past(&kind)?;

        Ok(NodeAttributes {
            label: self.label,
            description: self.description,
            audience: self.audience.unwrap_or_default(),
            condition: condition(&self.condition)?,
            kind,
        })
    }
}

impl OptionInput {
    fn into_option(self) -> ChoiceOption {
        ChoiceOption {
            id: self.id.unwrap_or_default(),
            label: self.label,
            value: self.value,
        }
    }
}

/// The options of a choice, which its form lists.
fn inline(options: Option<Vec<OptionInput>>) -> ChoiceOptions {
    ChoiceOptions::Inline {
        items: options
            .unwrap_or_default()
            .into_iter()
            .map(OptionInput::into_option)
            .collect(),
    }
}

/// The condition the form sent, if it sent one, read from the lists it is written as.
fn condition(sent: &Sometimes<Option<serde_json::Value>>) -> laravel::Result<Option<Condition>> {
    let Some(Some(written)) = sent.present() else {
        return Ok(None);
    };

    match Condition::parse(written) {
        Ok(condition) => Ok(Some(condition)),
        Err(error) => invalid!("condition" => error.to_string()),
    }
}

/// The bound of a date or of a moment, which the form writes out.
fn written<T: FromStr>(field: &str, bound: Option<String>, message: &str) -> laravel::Result<Option<T>> {
    let Some(bound) = bound else {
        return Ok(None);
    };

    match bound.parse() {
        Ok(bound) => Ok(Some(bound)),
        Err(_) => invalid!(field.to_owned() => message.to_owned()),
    }
}

/// Refuses a bound in the future to a date that has to be in the past, which no answer could
/// reach. Both bounds are told of. A bound in the past stays there, so the schema is checked
/// against the time only when a node is changed. A bound is in no time zone, and who sets it may be
/// in any: it is in the future once it is everywhere, the time zone furthest ahead included.
fn check_past(kind: &NodeKind) -> laravel::Result<()> {
    let now = laravel::now().with_time_zone(tz::offset(14).to_time_zone()).datetime();
    let future = match kind {
        NodeKind::Date {
            past: true, min, max, ..
        } => after(min, max, &now.date()),
        NodeKind::DateTime {
            past: true, min, max, ..
        } => after(min, max, &now),
        _ => Vec::new(),
    };

    if future.is_empty() {
        return Ok(());
    }

    let mut errors = InvalidInput::new();
    for field in future {
        errors.add(field, "This can't be in the future, as the date has to be in the past.");
    }

    Err(errors.into())
}

/// The bounds that come after the limit, by the names of their fields.
fn after<T: PartialOrd>(min: &Option<T>, max: &Option<T>, limit: &T) -> Vec<&'static str> {
    [("earliest", min), ("latest", max)]
        .into_iter()
        .filter(|(_, bound)| bound.as_ref().is_some_and(|bound| bound > limit))
        .map(|(field, _)| field)
        .collect()
}

/// The bound of an integer, which the form sends as any number.
fn whole(field: &str, bound: Option<f64>) -> laravel::Result<Option<i64>> {
    let Some(bound) = bound else {
        return Ok(None);
    };

    if bound.fract() != 0.0 || bound.abs() > NodeKind::MAX_SAFE_INTEGER as f64 {
        invalid!(field.to_owned() => format!(
            "This has to be a whole number, between -{max} and {max}.",
            max = NodeKind::MAX_SAFE_INTEGER
        ));
    }

    Ok(Some(bound as i64))
}

/// The bound of a decimal number, which keeps only so many decimals.
fn decimal(field: &str, bound: Option<f64>) -> laravel::Result<Option<f64>> {
    if bound.is_some_and(|bound| !NodeKind::keeps_decimals(bound)) {
        invalid!(field.to_owned() => SchemaError::TooManyDecimals.to_string());
    }

    Ok(bound)
}

/// What the schema refuses of a node goes back to its form, which stays open with what was
/// typed: under the field to correct when it is one of the node's attributes, and under `node`
/// when it comes of what the schema has become meanwhile. The bounds of a date are fields of their
/// own, and so are the rules of a condition: `condition.1` for its second one.
fn for_the_form(error: laravel::Error, node_type: NodeType) -> laravel::Error {
    let Some(refusal) = error.downcast_ref::<SchemaError>() else {
        return error;
    };

    let field = match refusal {
        SchemaError::ConditionRefused(issues) => {
            let mut errors = InvalidInput::new();

            for issue in issues {
                // A rule on its own is the first one, as it would be among others.
                let rule = issue.rule.last().copied().unwrap_or(0);

                errors.add(format!("condition.{rule}"), issue.issue.to_string());
            }

            return errors.into();
        }
        SchemaError::ConditionMalformed(_) => "condition",
        SchemaError::BlankLabel => "label",
        SchemaError::TypeChange | SchemaError::RetypeNotAllowed => "kind",
        SchemaError::AudienceWidened => "audience",
        SchemaError::UnitRemoved | SchemaError::UnitNotConvertible => "unit",
        SchemaError::ZeroMaxLength => "max_length",
        SchemaError::MinAboveMax if matches!(node_type, NodeType::Date | NodeType::DateTime) => "earliest",
        SchemaError::MinAboveMax | SchemaError::BoundOutOfRange | SchemaError::TooManyDecimals => "min",
        SchemaError::BlankOptionLabel
        | SchemaError::DuplicateOptionLabel(_)
        | SchemaError::BlankOptionValue
        | SchemaError::DuplicateOptionValue(_)
        | SchemaError::NoOptions
        | SchemaError::TooManyOptions => "options",
        _ => "node",
    };

    let mut errors = InvalidInput::new();
    errors.add(field, error.to_string());

    errors.into()
}
