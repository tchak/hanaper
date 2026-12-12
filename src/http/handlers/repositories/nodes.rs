pub mod position;

use laravel::prelude::*;
use laravel::validation::{InvalidInput, invalid};
use serde::{Deserialize, Serialize};

use crate::http::Notice;
use crate::http::handlers::repositories::schema;
use crate::models::schema::{
    Audience, Children, ChoiceOption, ChoiceOptions, NodeAttributes, NodeId, NodeKind, NoticeLevel, OptionId, Position,
    SchemaError,
};
use crate::models::{Repository, User};
use crate::policies::RepositoryPolicy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NodeType {
    Section,
    Repetition,
    Notice,
    Text,
    Integer,
    Float,
    Boolean,
    Choice,
}

/// A node as its form sends it: what every node has, and what its type takes of the rest.
#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct NodeInput {
    /// Where a new node goes.
    parent: Option<NodeId>,
    after: Option<NodeId>,
    /// How many times the node had been changed when its form was opened. A new node has none.
    edits: Option<u32>,
    #[validate(required, max_length(200))]
    label: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    kind: NodeType,
    required: Option<bool>,
    #[validate(min_value(1), label = "maximum length")]
    max_length: Option<u32>,
    #[validate(label = "minimum")]
    min: Option<f64>,
    #[validate(label = "maximum")]
    max: Option<f64>,
    level: Option<NoticeLevel>,
    options: Option<Vec<OptionInput>>,
}

#[laravel::input]
pub struct OptionInput {
    /// Left out for a new option.
    id: Option<OptionId>,
    // Named without their place in the list: a message is shown under the field of its option.
    #[validate(required, max_length(200), label = "label")]
    label: String,
    #[validate(max_length(200), label = "value")]
    value: Option<String>,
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

pub async fn store(repository: Repository, Valid(input): Valid<NodeInput>) -> laravel::Result<Redirect> {
    let (attributes, position) = input.into_node()?;

    repository
        .edit_schema(|schema| schema.add_node(attributes, position))
        .await
        .map_err(for_the_form)?;

    Notice::NodeAdded.flash()?;

    Ok(redirect!(schema::show, &repository))
}

pub async fn update(
    repository: Repository,
    Params(params): Params<NodeParams>,
    Valid(input): Valid<NodeInput>,
) -> laravel::Result<Redirect> {
    let edits = input.edits.unwrap_or_default();
    let (attributes, _) = input.into_node()?;

    repository
        .edit_schema_against_published(|schema, published| {
            schema.check_edits(&params.node, edits)?;
            schema.update_node(&params.node, attributes, published)
        })
        .await
        .map_err(for_the_form)?;

    Notice::NodeUpdated.flash()?;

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

    repository
        .edit_schema(|schema| schema.remove_node(&params.node, children))
        .await?;

    Notice::NodeRemoved.flash()?;

    Ok(redirect!(schema::show, &repository))
}

impl NodeInput {
    fn into_node(self) -> laravel::Result<(NodeAttributes, Position)> {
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
            NodeType::Integer => NodeKind::Integer {
                required,
                min: whole("min", self.min)?,
                max: whole("max", self.max)?,
            },
            NodeType::Float => NodeKind::Float {
                required,
                min: decimal("min", self.min)?,
                max: decimal("max", self.max)?,
            },
            NodeType::Boolean => NodeKind::Boolean { required },
            NodeType::Choice => NodeKind::Choice {
                required,
                options: ChoiceOptions::Inline {
                    items: self
                        .options
                        .unwrap_or_default()
                        .into_iter()
                        .map(OptionInput::into_option)
                        .collect(),
                },
            },
        };

        let attributes = NodeAttributes {
            label: self.label,
            description: self.description,
            audience: Audience::Everyone,
            kind,
        };
        let position = Position {
            parent: self.parent,
            after: self.after,
        };

        Ok((attributes, position))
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

/// The bound of an integer, which the form sends as any number.
fn whole(field: &str, bound: Option<f64>) -> laravel::Result<Option<i64>> {
    let Some(bound) = bound else {
        return Ok(None);
    };

    if bound.fract() != 0.0 || bound.abs() > NodeKind::MAX_SAFE_INTEGER as f64 {
        invalid!(field.to_owned() => "This has to be a whole number, of 15 digits at most.");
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
/// when it comes of what the schema has become meanwhile.
fn for_the_form(error: laravel::Error) -> laravel::Error {
    let Some(refusal) = error.downcast_ref::<SchemaError>() else {
        return error;
    };

    let field = match refusal {
        SchemaError::BlankLabel => "label",
        SchemaError::ZeroMaxLength => "max_length",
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
