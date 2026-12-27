pub mod options;
pub mod position;

use std::collections::BTreeMap;
use std::str::FromStr;

use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::civil;
use laravel::validation::{InvalidInput, Sometimes, invalid};
use serde::Deserialize;

use crate::http::handlers::repositories::schema;
use crate::http::{Notice, SingleLine};
use crate::models::schema::{
    Audience, Children, ChoiceOption, ChoiceOptions, Condition, FillingOption, NodeAttributes, NodeId, NodeKind,
    NodeType, NoticeLevel, OptionId, Position, Schema, SchemaError, Unit,
};
use crate::models::{FormOptions, Import, ImportError, ImportMode, Repository, SetEdits, User};
use crate::policies::RepositoryPolicy;

/// A node as its form sends it: what every node has, and what its type takes of the rest.
#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct NodeInput {
    #[validate(required, max_length(200), SingleLine)]
    label: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    /// Left out, a new node is for everyone, and one that is updated stays for whom it was.
    audience: Option<Audience>,
    kind: NodeType,
    /// Whether only a choice fills it in: it then takes none of what an answer is held to.
    read_only: Option<bool>,
    required: Option<bool>,
    #[validate(min_value(1), label = "maximum length")]
    max_length: Option<u32>,
    #[validate(label = "minimum")]
    min: Option<f64>,
    #[validate(label = "maximum")]
    max: Option<f64>,
    positive: Option<bool>,
    /// What a number is counted in, if anything.
    unit: Option<Unit>,
    /// The bounds of a date, or of a date and a time: `2024-05-10`, or `2024-05-10T14:30`.
    #[validate(max_length(40), label = "earliest date")]
    earliest: Option<String>,
    #[validate(max_length(40), label = "latest date")]
    latest: Option<String>,
    past: Option<bool>,
    level: Option<NoticeLevel>,
    /// The options a choice lists itself. Left out, a choice whose options an option set keeps
    /// goes on with them.
    #[validate(max_items(100))]
    options: Option<Vec<OptionInput>>,
    /// The fields that picking one of those options fills in, and no other: see
    /// `OptionInput::cells`.
    #[validate(max_items(20), distinct)]
    fills: Option<Vec<NodeId>>,
    /// The import a choice takes its options from: see `Import`.
    import: Option<Uuid>,
    import_mode: Option<ImportMode>,
    /// The options that are given another label or another value, as they are from then on, and
    /// those that are removed, for a choice whose options an option set keeps: see `SetEdits`.
    #[validate(max_items(500))]
    changed_options: Option<Vec<ChangedOptionInput>>,
    #[validate(max_items(500))]
    removed_options: Option<Vec<OptionId>>,
    /// The fields that picking one of those options no longer fills in.
    #[validate(max_items(500))]
    removed_fills: Option<Vec<NodeId>>,
    /// When the node is shown, the way a condition is written: `[">=", "node:jqbms", 18]`. Sent
    /// as `null`, the node is always shown. Left out, a node that is updated keeps the one it has.
    condition: Sometimes<Option<serde_json::Value>>,
}

#[laravel::input]
pub struct ChangedOptionInput {
    #[validate(max_length(20))]
    id: OptionId,
    #[validate(required, max_length(200), SingleLine, label = "label")]
    label: String,
    #[validate(max_length(200), SingleLine, label = "value")]
    value: Option<String>,
}

#[laravel::input]
pub struct OptionInput {
    /// Left out for a new option.
    #[validate(max_length(20))]
    id: Option<OptionId>,
    // Named without their place in the list: a message is shown under the field of its option.
    #[validate(required, max_length(200), SingleLine, label = "label")]
    label: String,
    #[validate(max_length(200), SingleLine, label = "value")]
    value: Option<String>,
    /// What picking it fills in other fields with, by field, written the way the cells of an import
    /// are. A blank one leaves the field as it is.
    cells: Option<BTreeMap<NodeId, Option<String>>>,
}

/// Where a new node goes: first in its parent, or right after one of the parent's nodes.
#[laravel::query]
pub struct Place {
    /// None for a page.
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
    /// How many those are, at any depth, as whoever removes them with it was told.
    held: Option<usize>,
}

pub async fn store(
    repository: Repository,
    Query(place): Query<Place>,
    Valid(mut input): Valid<NodeInput>,
) -> laravel::Result<Redirect> {
    let node_type = input.kind;
    let has_import = input.import.is_some();
    let options = input.options();
    let mut attributes = input.into_attributes()?;
    let position = Position {
        parent: place.parent,
        after: place.after,
    };

    repository
        .edit_node(None, options, |schema, _, options| {
            if let Some(options) = options {
                attributes.kind.set_options(options);
            }

            schema.add_node(attributes, position)?;

            Ok(Vec::new())
        })
        .await
        .map_err(|error| for_the_form(error, node_type, has_import))?;

    match node_type {
        NodeType::Page => Notice::PageAdded.flash()?,
        _ => Notice::NodeAdded.flash()?,
    }

    Ok(redirect!(schema::show, &repository))
}

pub async fn update(
    repository: Repository,
    Params(params): Params<NodeParams>,
    Query(seen): Query<Seen>,
    Valid(mut input): Valid<NodeInput>,
) -> laravel::Result<Redirect> {
    let audience = input.audience;
    let keeps_condition = input.condition.is_missing();
    let node_type = input.kind;
    let has_import = input.import.is_some();
    let options = input.options();
    let mut attributes = input.into_attributes()?;
    let mut lost_fills = false;
    // What the choice that fills this one in names of its options may no longer be among them.
    let unnamed = match node_type {
        NodeType::Choice => repository.unnamed_for(&params.node).await?,
        _ => None,
    };

    let incomplete = repository
        .edit_node(
            Some((&params.node, seen.edits)),
            options,
            |schema, published, options| {
                if let Some(node) = schema.node(&params.node) {
                    if audience.is_none() {
                        attributes.audience = node.attributes.audience;
                    }

                    if keeps_condition {
                        attributes.condition = node.attributes.condition.clone();
                    }
                }

                if let Some(options) = options {
                    attributes.kind.set_options(options);
                }

                let before = schema.clone();
                let asked: Vec<NodeId> = attributes.kind.fills().iter().map(|fill| fill.node.clone()).collect();
                let incomplete = schema.update_node(&params.node, attributes, published)?;
                lost_fills = schema.lost_fills(&before, Some((&params.node, &asked)));

                Ok(incomplete)
            },
        )
        .await
        .map_err(|error| for_the_form(error, node_type, has_import))?;

    let notice = match incomplete.is_empty() {
        true if node_type == NodeType::Page => Notice::PageUpdated,
        true => Notice::NodeUpdated,
        false => Notice::NodeUpdatedConditionsIncomplete,
    };
    let unnamed_by = match node_type {
        NodeType::Choice => repository.unnamed_for(&params.node).await?,
        _ => None,
    };
    let unnamed_by = unnamed_by.filter(|(_, cells)| {
        let named_before = |cell: &String| unnamed.as_ref().is_none_or(|(_, before)| !before.contains(cell));

        cells.iter().any(named_before)
    });
    notice.flash_with_fills(lost_fills, unnamed_by.as_ref().map(|(choice, _)| choice.as_str()))?;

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
    let mut lost_fills = false;

    let (removed, incomplete, opened_first_page) = repository
        .edit_schema(|schema| {
            if children == Children::Remove {
                schema.check_contents(&params.node, removal.held.unwrap_or_default())?;
            }

            let before = schema.clone();
            let (removed, incomplete) = schema.remove_node(&params.node, children)?;
            lost_fills = schema.lost_fills(&before, None);

            Ok((removed, incomplete, schema.opened_first_page(&before)))
        })
        .await?;

    let notice = match incomplete.is_empty() {
        // Nothing in the form shows that the condition is gone, unlike those left to complete.
        _ if opened_first_page => Notice::PageRemovedFirstPageOpened,
        true if removed.attributes.kind == NodeKind::Page => Notice::PageRemoved,
        true => Notice::NodeRemoved,
        false => Notice::NodeRemovedConditionsIncomplete,
    };
    notice.flash_with_lost_fills(lost_fills)?;

    Ok(redirect!(schema::show, &repository))
}

impl NodeInput {
    /// What the node says of its options, for a choice: those it lists, when it lists any, with the
    /// fields they fill in, the import it is given, which takes the place of the options the choice had unless it is to
    /// add to them, what it changes of the options an option set keeps, and the fields they no
    /// longer fill in.
    fn options(&mut self) -> Option<FormOptions> {
        if !matches!(self.kind, NodeType::Choice | NodeType::ChoiceList) {
            return None;
        }

        let listed = self.options.take();
        let changed = self.changed_options.take().unwrap_or_default();

        Some(FormOptions {
            listed: listed.map(|options| options.into_iter().map(OptionInput::into_option).collect()),
            filled: self.fills.take().unwrap_or_default(),
            import: self.import.map(|set| Import {
                set,
                mode: self.import_mode.unwrap_or_default(),
            }),
            edits: SetEdits {
                changed: changed.into_iter().map(ChangedOptionInput::into_option).collect(),
                removed: self.removed_options.take().unwrap_or_default(),
            },
            unfilled: self.removed_fills.take().unwrap_or_default(),
        })
    }

    fn into_attributes(self) -> laravel::Result<NodeAttributes> {
        let required = self.required.unwrap_or(false);
        // A choice is given its options once they are settled: see `options`.
        let options = || ChoiceOptions::inline([]);

        let kind = match self.kind {
            NodeType::Page => NodeKind::Page,
            NodeType::Section => NodeKind::Section,
            NodeType::Repetition => NodeKind::Repetition,
            NodeType::FieldSet => NodeKind::FieldSet,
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
                positive: self.positive.unwrap_or(false),
                min: whole("min", self.min)?,
                max: whole("max", self.max)?,
                unit: self.unit,
            },
            NodeType::Float => NodeKind::Float {
                required,
                positive: self.positive.unwrap_or(false),
                min: decimal("min", self.min)?,
                max: decimal("max", self.max)?,
                unit: self.unit,
            },
            NodeType::Date => NodeKind::Date {
                required,
                past: self.past.unwrap_or(false),
                min: date("earliest", self.earliest)?,
                max: date("latest", self.latest)?,
            },
            NodeType::DateTime => NodeKind::DateTime {
                required,
                past: self.past.unwrap_or(false),
                min: moment("earliest", self.earliest)?,
                max: moment("latest", self.latest)?,
            },
            NodeType::Boolean => NodeKind::Boolean { required },
            NodeType::Choice => NodeKind::Choice {
                required,
                options: options(),
            },
            NodeType::ChoiceList => NodeKind::ChoiceList {
                required,
                options: options(),
            },
        };

        check_past(&kind)?;

        Ok(NodeAttributes {
            label: self.label,
            description: self.description,
            audience: self.audience.unwrap_or_default(),
            read_only: self.read_only.unwrap_or(false),
            condition: condition(&self.condition)?,
            kind,
        })
    }
}

impl OptionInput {
    fn into_option(self) -> FillingOption {
        let cells = self.cells.unwrap_or_default().into_iter();

        FillingOption {
            option: ChoiceOption {
                id: self.id.unwrap_or_default(),
                label: self.label,
                value: self.value,
            },
            cells: cells.filter_map(|(field, cell)| Some((field, cell?))).collect(),
        }
    }
}

impl ChangedOptionInput {
    fn into_option(self) -> ChoiceOption {
        ChoiceOption {
            id: self.id,
            label: self.label,
            value: self.value,
        }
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

/// The bound of a date, which the form writes out.
fn date(field: &str, bound: Option<String>) -> laravel::Result<Option<civil::Date>> {
    let is_in_range = |date: &civil::Date| NodeKind::is_date_in_range(*date);

    written(field, bound, is_in_range, lang::get!("This has to be a date."))
}

/// The bound of a date and a time, which the form writes out.
fn moment(field: &str, bound: Option<String>) -> laravel::Result<Option<civil::DateTime>> {
    let is_in_range = |moment: &civil::DateTime| NodeKind::is_date_in_range(moment.date());

    written(
        field,
        bound,
        is_in_range,
        lang::get!("This has to be a date and a time."),
    )
}

fn written<T: FromStr>(
    field: &str,
    bound: Option<String>,
    is_in_range: impl Fn(&T) -> bool,
    message: String,
) -> laravel::Result<Option<T>> {
    let Some(bound) = bound else {
        return Ok(None);
    };

    match bound.parse().ok().filter(is_in_range) {
        Some(bound) => Ok(Some(bound)),
        None => invalid!(field.to_owned() => message),
    }
}

/// Refuses a bound in the future to a date that has to be in the past, which no answer could
/// reach. Both bounds are told of. A bound in the past stays there, so the schema is checked
/// against the time only when a node is changed: see `Schema::latest_now`.
fn check_past(kind: &NodeKind) -> laravel::Result<()> {
    let now = Schema::latest_now();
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
        errors.add(
            field,
            lang::get!("This can't be in the future, as the date has to be in the past."),
        );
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
        invalid!(field.to_owned() => lang::get!(
            "This has to be a whole number, between -:max and :max.",
            max = NodeKind::MAX_SAFE_INTEGER,
        ));
    }

    Ok(Some(bound as i64))
}

/// The bound of a decimal number, which keeps only so many decimals.
fn decimal(field: &str, bound: Option<f64>) -> laravel::Result<Option<f64>> {
    if bound.is_some_and(|bound| !NodeKind::is_in_range(bound)) {
        invalid!(field.to_owned() => lang::get!(
            "This has to be a number between -:max and :max.",
            max = NodeKind::MAX_SAFE_INTEGER,
        ));
    }

    if bound.is_some_and(|bound| !NodeKind::keeps_decimals(bound)) {
        invalid!(field.to_owned() => SchemaError::TooManyDecimals.to_string());
    }

    Ok(bound)
}

/// What the schema refuses of a node goes back to its form, which stays open with what was
/// typed: under the field to correct when it is one of the node's attributes, and under `node`
/// when it comes of what the schema has become meanwhile. The bounds of a date are fields of their
/// own, and so are the rules of a condition: `condition.1` for its second one. The fields that the
/// options fill in are those of the import, for a form that `has_import`.
fn for_the_form(error: laravel::Error, node_type: NodeType, has_import: bool) -> laravel::Error {
    if error.downcast_ref::<ImportError>().is_some() {
        let mut errors = InvalidInput::new();
        errors.add("import", error.to_string());

        return errors.into();
    }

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
        SchemaError::NegativeBounds { min, max } => {
            let mut errors = InvalidInput::new();

            for (field, _) in [("min", min), ("max", max)]
                .into_iter()
                .filter(|(_, negative)| **negative)
            {
                errors.add(field, error.to_string());
            }

            return errors.into();
        }
        SchemaError::CellsRefused(cells) => {
            let mut errors = InvalidInput::new();

            for cell in cells {
                errors.add(
                    format!("options.{}.cells.{}", cell.option, cell.field),
                    cell.error.to_string(),
                );
            }

            return errors.into();
        }
        SchemaError::ConditionMalformed(_) => "condition",
        // Those a choice had are dropped rather than refused.
        SchemaError::FillsFromSeveralOptions | SchemaError::CantBeFilledIn(_) | SchemaError::AlreadyFilledIn(_) => {
            match has_import {
                true => "import",
                false => "fills",
            }
        }
        SchemaError::BlankLabel => "label",
        SchemaError::TypeChange | SchemaError::RetypeNotAllowed => "kind",
        SchemaError::AudienceWidened | SchemaError::PageForReviewers => "audience",
        SchemaError::ReadOnlyType | SchemaError::ReadOnlyForReviewers | SchemaError::ReadOnlyWithRules => "read_only",
        SchemaError::UnitRemoved | SchemaError::UnitNotConvertible => "unit",
        SchemaError::MaxLengthOutOfRange => "max_length",
        SchemaError::MinAboveMax | SchemaError::BoundOutOfRange
            if matches!(node_type, NodeType::Date | NodeType::DateTime) =>
        {
            "earliest"
        }
        SchemaError::MinAboveMax | SchemaError::BoundOutOfRange | SchemaError::TooManyDecimals => "min",
        SchemaError::BlankOptionLabel
        | SchemaError::DuplicateOptionLabel(_)
        | SchemaError::DuplicateOptionValue(_)
        | SchemaError::NoOptions
        | SchemaError::TooManyOptions
        | SchemaError::OptionsInSet
        | SchemaError::OptionsNotInSet => "options",
        _ => "node",
    };

    let mut errors = InvalidInput::new();
    errors.add(field, error.to_string());

    errors.into()
}
