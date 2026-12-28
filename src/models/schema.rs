use std::collections::{HashMap, HashSet};
use std::fmt;
use std::iter;
use std::mem;

use laravel::Enum;
use laravel::db;
use laravel::errors::Status;
use laravel::lang;
use laravel::str::Uuid;
use laravel::time::{civil, tz};
use serde::{Deserialize, Serialize};

mod aggregate;
mod cell;
pub mod condition;
mod diff;
mod fill;
mod routing;
mod unit;
mod visibility;

use super::ids::nth_id;
use condition::{ConditionIssue, Contradiction, NeverHolds, Scope};

pub use super::ids::{NodeId, OptionId};
pub use aggregate::{AggregateFillable, AggregateSchema};
pub use cell::{CellError, MAX_CELL};
pub use condition::{Condition, ParseError};
pub(in crate::models) use diff::filled_in_both;
pub use diff::{
    Bound, Change, ConditionSource, DescribedCondition, NodeChange, OptionChange, OptionChanges, PropertyChange,
    SchemaDiff, Values,
};
pub use fill::{Cells, Fill, FillColumn, FillingOption, RefusedCell};
pub use routing::{RouteIssue, Routing};
pub use unit::{Dimension, Unit};
pub use visibility::{Answered, Hidden, Layout};

/// The form a revision of a repository asks for: pages, which hold a tree of sections, repetitions,
/// field sets, notices and fields. A schema is only changed through its mutations, each of which
/// either leaves it valid or leaves it as it was.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Schema {
    /// How many ids were handed out. It follows the schema from revision to revision and into a
    /// duplicate of its repository, so an id is never handed out twice, even once its node is gone.
    next_id: u64,
    nodes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    /// How many times its attributes were changed. It tells a change prepared from the node as
    /// it is from one prepared from what it was: see `check_edits`.
    #[serde(default)]
    pub edits: u32,
    /// The unit a number was first published with, which it keeps whatever unit or type it is
    /// given afterwards. A number published without a unit was counted in the unit it is given
    /// later all along, see `check_unit`: an answer given with no unit is counted in this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_unit: Option<Unit>,
    #[serde(flatten)]
    pub attributes: NodeAttributes,
    /// Only a page, a section, a repetition or a field set has any.
    #[serde(default)]
    pub children: Vec<Node>,
}

/// What a node is, apart from where it is: what adding and updating one take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeAttributes {
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub audience: Audience,
    /// Whether a field is only ever filled in by the option picked of a choice, which nobody can
    /// correct: nothing is then asked of its answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub read_only: bool,
    /// When the node is shown, for one that isn't always. It hides what the node holds with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
    #[serde(flatten)]
    pub kind: NodeKind,
}

/// Who a node is for. What a node for the reviewers holds is for them too, wherever it goes
/// from there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    /// The applicant and the reviewers.
    #[default]
    Everyone,
    /// The reviewers only.
    Reviewers,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeKind {
    /// A step of the form, at its top. It is for everyone, and the first one is always shown.
    Page,
    Section,
    /// A block the applicant fills in as many times as needed.
    Repetition,
    /// A few fields that go together, with the notices that explain them. It goes anywhere on a
    /// page but in another one, and isn't counted among the sections, however deep it is.
    FieldSet,
    /// An explanation or a warning, which its description words.
    Notice {
        level: NoticeLevel,
    },
    /// A line of text.
    Text {
        required: bool,
        max_length: Option<u32>,
    },
    /// Text that runs over as many lines as it takes.
    TextLong {
        required: bool,
        max_length: Option<u32>,
    },
    Integer {
        required: bool,
        /// Whether the number has to be positive, zero included.
        positive: bool,
        min: Option<i64>,
        max: Option<i64>,
        /// What the number and its bounds are counted in, if anything.
        unit: Option<Unit>,
    },
    Float {
        required: bool,
        /// Whether the number has to be positive, zero included.
        positive: bool,
        min: Option<f64>,
        max: Option<f64>,
        unit: Option<Unit>,
    },
    Date {
        required: bool,
        /// Whether the date has to be in the past, today included.
        past: bool,
        min: Option<civil::Date>,
        max: Option<civil::Date>,
    },
    /// A date and a time of day, to the minute, in no time zone.
    #[serde(rename = "datetime")]
    DateTime {
        required: bool,
        /// Whether the moment has to be in the past.
        past: bool,
        min: Option<civil::DateTime>,
        max: Option<civil::DateTime>,
    },
    Boolean {
        required: bool,
    },
    /// One of its options.
    Choice {
        required: bool,
        options: ChoiceOptions,
    },
    /// As many of its options as apply.
    ChoiceList {
        required: bool,
        options: ChoiceOptions,
    },
}

/// What a node is, without what its type adds: what a node can be given, and what it can become.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NodeType {
    Page,
    Section,
    Repetition,
    FieldSet,
    Notice,
    Text,
    TextLong,
    Integer,
    Float,
    Date,
    #[serde(rename = "datetime")]
    DateTime,
    Boolean,
    Choice,
    ChoiceList,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NoticeLevel {
    #[default]
    Info,
    Warning,
}

/// A few options are written in the schema. Many are kept, in order, in an option set, which the
/// schema only names, with the version of its options that the choice goes by. Either way, what an
/// option fills in other fields with is kept with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum ChoiceOptions {
    Inline {
        items: Vec<FillingOption>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fills: Vec<Fill>,
    },
    OptionSet {
        option_set_id: Uuid,
        version: i32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        fills: Vec<Fill>,
    },
}

/// The options an option set had at one of its versions, as a schema names them. What is told
/// of them by set goes by it written out: `0195f3a2-…@2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SetVersion {
    pub option_set_id: Uuid,
    pub version: i32,
}

impl fmt::Display for SetVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}@{}", self.option_set_id, self.version)
    }
}

impl Serialize for SetVersion {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl SetVersion {
    /// The options of a choice that goes by the set, and fills in the fields from them.
    pub fn filling(self, fills: Vec<Fill>) -> ChoiceOptions {
        ChoiceOptions::OptionSet {
            option_set_id: self.option_set_id,
            version: self.version,
            fills,
        }
    }
}

impl ChoiceOptions {
    /// The option set that keeps the options, at the version they are gone by, for those that are
    /// not listed.
    pub fn set(&self) -> Option<SetVersion> {
        match *self {
            ChoiceOptions::Inline { .. } => None,
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => Some(SetVersion { option_set_id, version }),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, db::FromRow)]
pub struct ChoiceOption {
    /// Left out for a new option, which the schema then gives one.
    #[serde(default)]
    pub id: OptionId,
    pub label: String,
    /// What an answer is known by outside the form, where the label doesn't do.
    #[serde(default)]
    pub value: Option<String>,
}

/// Tells options apart as they come, by their labels and, for those that have one, by their
/// values. Each comes with its place, to tell which one another is like. The options a choice
/// lists itself, those an option set is given and those an import brings are all told apart here.
#[derive(Debug, Default)]
pub struct Distinct {
    labels: HashMap<String, u64>,
    values: HashMap<String, u64>,
}

/// What an option has that one before it had, with the place of that one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alike {
    Label(u64),
    Value(u64),
}

/// Something a schema asks to be filled in, and where it asks for it: a field, or a repetition,
/// which is filled in a row at a time.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fillable<'a> {
    pub id: &'a NodeId,
    /// The labels of the nodes that hold it, from the top of the schema.
    pub path: Vec<&'a str>,
    #[serde(flatten)]
    pub attributes: &'a NodeAttributes,
    /// The repetition it is in, which it is then filled in for each row of.
    pub repetition: Option<&'a NodeId>,
}

/// Where a node goes: first in its parent, or right after one of the parent's children.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Position {
    /// None for the top of the schema, where the pages are.
    pub parent: Option<NodeId>,
    pub after: Option<NodeId>,
}

/// What becomes of the nodes a page, a section, a repetition or a field set holds when it is removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Children {
    /// The node has to be empty.
    #[default]
    Restrict,
    /// They go with it.
    Remove,
    /// They leave it for its parent, where they take its place or follow it. Those of a page go to
    /// the end of the page ahead of it or, for the first page, to the start of the next one. Those
    /// of a repetition can't: they would leave the repetition.
    Lift,
}

/// Why a schema refused a change. One that comes of what the schema has become meanwhile is a
/// conflict; one that comes of the attributes a node was given is theirs to correct.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error, Status)]
pub enum SchemaError {
    #[error("{}", lang::get!("There is no node `:id` in the schema.", id = .0))]
    #[status(404)]
    NodeNotFound(NodeId),
    #[error("{}", lang::get!("The node `:id`, where the node is going, is no longer in the schema.", id = .0))]
    #[status(409)]
    ParentNotFound(NodeId),
    #[error("{}", lang::get!("Only a page, a section, a repetition or a field set can hold other nodes."))]
    #[status(409)]
    NotAContainer,
    #[error("{}", lang::get!("The node to come after is not where the node is going."))]
    #[status(409)]
    NotASibling,
    #[error("{}", lang::get!("A node can't be moved into itself."))]
    #[status(409)]
    IntoItself,
    #[error("{}", lang::get!("A node can't be moved into or out of a repetition."))]
    #[status(409)]
    CrossesRepetition,
    #[error("{}", lang::get!("A repetition can't hold another repetition."))]
    #[status(409)]
    NestedRepetition,
    #[error("{}", lang::get!("A field set can only hold fields and notices."))]
    #[status(409)]
    ContainerInFieldSet,
    #[error("{}", lang::get!("A page can't be inside another node."))]
    #[status(409)]
    NestedPage,
    #[error("{}", lang::get!("An element has to be on a page."))]
    #[status(409)]
    OutsidePage,
    #[error("{}", lang::get!("There is no other page for what the page holds to go to."))]
    #[status(409)]
    NoOtherPage,
    #[error("{}", lang::get!("Sections can be nested :max levels deep, and :repeated level deep in a repetition.", max = Schema::MAX_SECTION_DEPTH, repeated = Schema::MAX_REPEATED_SECTION_DEPTH))]
    #[status(409)]
    TooDeep,
    #[error("{}", lang::get!("A schema can hold :max nodes.", max = Schema::MAX_NODES))]
    #[status(409)]
    TooManyNodes,
    #[error("{}", lang::get!("The form holds more text than it can. Shorten or remove some of it first."))]
    #[status(409)]
    TooLarge,
    #[error("{}", lang::get!("The node has been changed since its properties were opened. Open them again to change it as it is now."))]
    #[status(409)]
    NodeChanged,
    #[error("{}", lang::get!("What the node holds has changed since it was shown. Look at it again before removing it."))]
    #[status(409)]
    ContentsChanged,
    #[error("{}", lang::get!("Only a field can change its type, and only to another type of field."))]
    #[status(409)]
    TypeChange,
    #[error("{}", lang::get!("The node still holds other nodes."))]
    #[status(409)]
    NotEmpty,
    #[error("{}", lang::get!("A node that has been published can't become this type."))]
    #[status(409)]
    RetypeNotAllowed,
    #[error("{}", lang::get!("A node that has been published for the reviewers only can't be opened to everyone."))]
    #[status(409)]
    AudienceWidened,
    #[error("{}", lang::get!("A page is always for everyone."))]
    #[status(422)]
    PageForReviewers,
    #[error("{}", lang::get!("Only a text, a number, a date or a switch can be read-only."))]
    #[status(422)]
    ReadOnlyType,
    #[error("{}", lang::get!("A field for the reviewers only can't be read-only."))]
    #[status(422)]
    ReadOnlyForReviewers,
    #[error("{}", lang::get!("A read-only field can't have to be filled in, nor have a limit: nobody could correct it."))]
    #[status(422)]
    ReadOnlyWithRules,
    #[error("{}", lang::get!("A number that has been published with a unit can't go without one."))]
    #[status(409)]
    UnitRemoved,
    #[error("{}", lang::get!("A number that has been published with a unit can only be given one that it converts to."))]
    #[status(409)]
    UnitNotConvertible,
    #[error("{}", lang::get!("A node needs a label."))]
    #[status(422)]
    BlankLabel,
    #[error("{}", lang::get!("A maximum length has to be between 1 and :max.", max = NodeKind::MAX_TEXT_LENGTH))]
    #[status(422)]
    MaxLengthOutOfRange,
    #[error("{}", lang::get!("A minimum can't be above the maximum."))]
    #[status(422)]
    MinAboveMax,
    #[error("{}", lang::get!("A minimum or maximum is out of range."))]
    #[status(422)]
    BoundOutOfRange,
    #[error("{}", lang::get!("This can't be negative, as the number has to be positive or zero."))]
    #[status(422)]
    NegativeBounds { min: bool, max: bool },
    #[error("{}", lang::get!("A decimal number can have :max decimals at most.", max = Schema::MAX_DECIMALS))]
    #[status(422)]
    TooManyDecimals,
    #[error("{}", lang::get!("An option needs a label."))]
    #[status(422)]
    BlankOptionLabel,
    #[error("{}", lang::get!("Two options of a choice can't share the label `:label`.", label = .0))]
    #[status(422)]
    DuplicateOptionLabel(String),
    #[error("{}", lang::get!("Two options of a choice can't share the value `:value`.", value = .0))]
    #[status(422)]
    DuplicateOptionValue(String),
    #[error("{}", lang::get!("A choice needs at least one option."))]
    #[status(422)]
    NoOptions,
    #[error("{}", lang::get!("A choice can list :max options itself.", max = Schema::MAX_INLINE_OPTIONS))]
    #[status(422)]
    TooManyOptions,
    #[error("{}", lang::get!("The options of this choice are listed with it, not kept in an option set."))]
    #[status(422)]
    OptionsNotInSet,
    #[error("{}", lang::get!("The options of this choice are kept in an option set, which it can't list itself."))]
    #[status(422)]
    OptionsInSet,
    #[error("{}", lang::get!("Only a choice of a single option can fill in other fields."))]
    #[status(422)]
    FillsFromSeveralOptions,
    #[error("{}", lang::get!("The field `:field` can't be filled in from this choice. It has to come after it, in the same repetition if it is in one, and can't be for everyone when the choice is for the reviewers only.", field = .0))]
    #[status(422)]
    CantBeFilledIn(String),
    #[error("{}", lang::get!("The field `:field` is filled in by another choice already.", field = .0))]
    #[status(422)]
    AlreadyFilledIn(String),
    /// With each of the cells that a field can't be filled in from.
    #[error("{}", lang::get!("Some of the options have something for a field that it doesn't take."))]
    #[status(422)]
    CellsRefused(Vec<RefusedCell>),
    #[error("{}", lang::get!("The option `:option` is not one of the node's options.", option = .0))]
    #[status(409)]
    UnknownOption(OptionId),
    #[error("{}", lang::get!("The option `:option` is listed twice.", option = .0))]
    #[status(409)]
    DuplicateOption(OptionId),
    #[error("{}", lang::get!("The schema has no ids left."))]
    #[status(409)]
    OutOfIds,
    #[error("{0}")]
    #[status(422)]
    ConditionMalformed(ParseError),
    /// With what the schema refuses of the condition: what it only lacks is left to complete.
    #[error("{}", lang::get!("A condition can't refer to this, or not this way."))]
    #[status(422)]
    ConditionRefused(Vec<ConditionIssue>),
}

/// What a schema lacks to be published. Its changes leave it valid, not complete: a form in the
/// making may still ask for nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "issue", rename_all = "snake_case")]
pub enum SchemaIssue {
    /// The schema has no field to fill in.
    NoFields,
    /// A page, a section, a repetition or a field set holds nothing.
    EmptyContainer { id: NodeId, label: String },
    /// The condition of a node lacks something: a source, an operator or a value.
    IncompleteCondition { id: NodeId, label: String },
    /// No choice fills in a read-only field, which then never has an answer.
    NeverFilled { id: NodeId, label: String },
    /// A node is never shown: no answers get its condition to hold along with those of all
    /// that has to be shown for it to be.
    NeverShown {
        id: NodeId,
        label: String,
        contradictions: Vec<Contradiction>,
    },
    /// A node can be shown, but never for some of the rules the `or` of its condition holds by.
    RulesNeverHold {
        id: NodeId,
        label: String,
        rules: Vec<NeverHolds>,
    },
}

impl Schema {
    pub const MAX_SECTION_DEPTH: usize = 3;
    pub const MAX_REPEATED_SECTION_DEPTH: usize = 1;
    /// How many nodes a schema holds in all, which keeps a change to it and a page of it light.
    pub const MAX_NODES: usize = 500;
    /// How many bytes a schema takes at most once written. The limits on what each node holds add
    /// up to hundreds of times this, and the schema is read and written whole.
    pub const MAX_SIZE: usize = 2 * 1024 * 1024;
    pub const MAX_INLINE_OPTIONS: usize = 100;
    /// How many decimals a decimal number keeps, wherever the schema holds one or asks for one.
    pub const MAX_DECIMALS: usize = 3;

    /// Its pages, and what they hold.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Its pages as the applicants are shown them: without the nodes for the reviewers only, nor
    /// what they hold, nor what a choice fills in, which may name them. Only its read-only fields
    /// are told, which go by whether the choice is answered.
    pub fn for_everyone(&self) -> Vec<Node> {
        fn keep(nodes: &[Node], read_only: &HashSet<&NodeId>) -> Vec<Node> {
            nodes
                .iter()
                .filter(|node| node.attributes.audience == Audience::Everyone)
                .map(|node| {
                    let mut attributes = node.attributes.clone();

                    if let Some(options) = attributes.kind.options_mut() {
                        options.conceal_fills(read_only);
                    }

                    Node {
                        id: node.id.clone(),
                        edits: node.edits,
                        first_unit: node.first_unit,
                        attributes,
                        children: keep(&node.children, read_only),
                    }
                })
                .collect()
        }

        let placed = self.placed();
        let read_only = placed
            .iter()
            .filter(|place| place.node.attributes.read_only)
            .map(|place| &place.node.id)
            .collect();

        keep(&self.nodes, &read_only)
    }

    /// The nodes that are for the reviewers only. Those of a published schema stay theirs: see
    /// `update_node`.
    pub fn nodes_for_reviewers(&self) -> Vec<&NodeId> {
        fn collect<'a>(nodes: &'a [Node], found: &mut Vec<&'a NodeId>) {
            for node in nodes {
                if node.attributes.audience == Audience::Reviewers {
                    found.push(&node.id);
                }

                collect(&node.children, found);
            }
        }

        let mut found = Vec::new();
        collect(&self.nodes, &mut found);

        found
    }

    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        fn find<'a>(nodes: &'a [Node], id: &NodeId) -> Option<&'a Node> {
            nodes.iter().find_map(|node| match node.id == *id {
                true => Some(node),
                false => find(&node.children, id),
            })
        }

        find(&self.nodes, id)
    }

    /// What there is to fill in, in the order of the schema and whatever holds it: the fields,
    /// and each repetition ahead of the fields it repeats.
    pub fn fillable_nodes(&self) -> Vec<Fillable<'_>> {
        Placed::fillable(&self.nodes)
    }

    /// Whether it can have the reviewers answer a field before they decide on an application.
    pub fn requires_review(&self) -> bool {
        self.placed()
            .iter()
            .map(|place| &place.node.attributes)
            .any(|attributes| attributes.audience == Audience::Reviewers && attributes.kind.is_required())
    }

    /// Every node, in the order of the schema, with where it is.
    pub fn placed(&self) -> Vec<Placed<'_>> {
        Placed::all(&self.nodes)
    }

    /// The time it is where the day is the furthest along. The dates of a form are in no time zone,
    /// and who sets or gives one may be in any: one is in the future once it is everywhere.
    pub fn latest_now() -> civil::DateTime {
        laravel::now().with_time_zone(tz::offset(14).to_time_zone()).datetime()
    }

    /// What keeps the schema from being published, in its order, at the moment `now`: what a
    /// date that has to be in the past can be depends on it. See `never_holding`.
    pub fn issues(&self, now: civil::DateTime) -> Vec<SchemaIssue> {
        let placed = Placed::all(&self.nodes);
        let mut never_holding: HashMap<NodeId, Vec<NeverHolds>> = HashMap::new();
        let mut issues = Vec::new();

        for never_holds in self.never_holding(now) {
            never_holding
                .entry(never_holds.node.clone())
                .or_default()
                .push(never_holds);
        }

        if !placed.iter().any(|placed| placed.node.attributes.kind.is_field()) {
            issues.push(SchemaIssue::NoFields);
        }

        let filled: HashSet<&NodeId> = placed
            .iter()
            .flat_map(|placed| placed.node.fills())
            .map(|fill| &fill.node)
            .collect();

        for (index, Placed { node, .. }) in placed.iter().enumerate() {
            let named = || (node.id.clone(), node.attributes.label.clone());

            if node.attributes.kind.is_container() && node.children.is_empty() {
                let (id, label) = named();
                issues.push(SchemaIssue::EmptyContainer { id, label });
            }

            if node.attributes.read_only && !filled.contains(&node.id) {
                let (id, label) = named();
                issues.push(SchemaIssue::NeverFilled { id, label });
            }

            let condition = node.attributes.condition.as_ref();
            if condition.is_some_and(|condition| condition.check(&Scope::at(&placed, index)).is_err()) {
                let (id, label) = named();
                issues.push(SchemaIssue::IncompleteCondition { id, label });
            }

            if let Some(mut rules) = never_holding.remove(&node.id) {
                let (id, label) = named();

                // A node that is never shown is told as a whole, and of nothing else.
                issues.push(match rules.first().is_some_and(|whole| whole.place.is_empty()) {
                    true => SchemaIssue::NeverShown {
                        id,
                        label,
                        contradictions: rules.swap_remove(0).contradictions,
                    },
                    false => SchemaIssue::RulesNeverHold { id, label, rules },
                });
            }
        }

        issues
    }

    /// The type of each node. Those of the published schema say what its nodes can become, and
    /// what the answers given to them are cast from.
    pub fn node_types(&self) -> HashMap<&NodeId, NodeType> {
        Placed::all(&self.nodes)
            .into_iter()
            .map(|placed| (&placed.node.id, placed.node.attributes.kind.node_type()))
            .collect()
    }

    /// The unit of each number that has one. Those of the published schema say what units its
    /// numbers can be given: see `check_unit`.
    pub fn units(&self) -> HashMap<&NodeId, Unit> {
        Placed::all(&self.nodes)
            .into_iter()
            .filter_map(|placed| Some((&placed.node.id, placed.node.attributes.kind.unit()?)))
            .collect()
    }

    /// The options each choice lists itself. Those of the published schema are what a choice that
    /// became a text can have back.
    pub fn inline_options(&self) -> HashMap<&NodeId, &[FillingOption]> {
        Placed::all(&self.nodes)
            .into_iter()
            .filter_map(|placed| Some((&placed.node.id, placed.node.attributes.kind.inline_options()?)))
            .collect()
    }

    /// The option sets the choices of the schema name, each at the version they go by.
    pub fn option_sets(&self) -> HashSet<SetVersion> {
        Placed::all(&self.nodes)
            .into_iter()
            .filter_map(|placed| placed.node.attributes.kind.option_set())
            .collect()
    }

    /// The options the node has or, once it has none, those it was published with: what a
    /// choice goes by when it is given no others.
    pub fn options_of<'a>(&'a self, id: &NodeId, published: Option<&'a Schema>) -> Option<&'a ChoiceOptions> {
        let options = |schema: &'a Schema| schema.node(id)?.attributes.kind.options();

        options(self).or_else(|| published.and_then(options))
    }

    /// The options the form of a choice lists, checked as those the choice lists itself are, short
    /// of how many they are: an import may yet add to them or take their place, and leave them to
    /// an option set, which takes them as they are given. `choice` is the node, unless it is new.
    pub fn listed(
        &self,
        choice: Option<&NodeId>,
        published: Option<&Schema>,
        mut items: Vec<FillingOption>,
    ) -> Result<Vec<FillingOption>, SchemaError> {
        let nodes = [Some(self), published].into_iter().flatten();
        let known: Vec<OptionId> = nodes
            .filter_map(|schema| schema.node(choice?))
            .flat_map(Node::option_ids)
            .collect();

        items.iter_mut().for_each(|item| item.option.trim());
        check_known(&items, &known)?;
        ChoiceOption::check_distinct(items.iter().map(|item| &item.option))?;

        Ok(items)
    }

    /// Gives those of the options that have none an id of the schema's, for the options an
    /// option set keeps: they are told apart the way the ones a choice lists itself are, and
    /// keep their ids from one to the other.
    pub fn identify<'a>(&mut self, options: impl IntoIterator<Item = &'a mut ChoiceOption>) -> Result<(), SchemaError> {
        for option in options.into_iter().filter(|option| option.id.is_unassigned()) {
            option.id = OptionId::from(take_id(&mut self.next_id)?);
        }

        Ok(())
    }

    /// The other types each node can be given, for those that can be given any: see `retype`.
    pub fn retypes(&self, published: Option<&Schema>) -> HashMap<&NodeId, Vec<NodeType>> {
        Placed::all(&self.nodes)
            .into_iter()
            .filter_map(|placed| {
                let node = placed.node;
                let current = node.attributes.kind.node_type();
                let published = published
                    .and_then(|published| published.node(&node.id))
                    .map(|published| published.attributes.kind.node_type());

                let types: Vec<NodeType> = NodeType::ALL
                    .into_iter()
                    .filter(|&to| to != current && retype(current, to, published).is_ok())
                    .collect();

                (!types.is_empty()).then_some((&node.id, types))
            })
            .collect()
    }

    /// Refuses a change prepared from the node as it was after so many changes to its attributes,
    /// once they have changed again: it would undo what it never saw.
    pub fn check_edits(&self, id: &NodeId, edits: u32) -> Result<(), SchemaError> {
        let node = self.node(id).ok_or_else(|| SchemaError::NodeNotFound(id.clone()))?;

        match node.edits == edits {
            true => Ok(()),
            false => Err(SchemaError::NodeChanged),
        }
    }

    pub fn add_node(&mut self, mut attributes: NodeAttributes, at: Position) -> Result<NodeId, SchemaError> {
        // A node that comes takes nothing from the others, so no condition is left to complete.
        let (id, _) = self.edit(|schema| {
            let id = NodeId::from(take_id(&mut schema.next_id)?);

            attributes.trim();
            identify_options(&mut schema.next_id, &mut attributes.kind, &[])?;
            schema.insert(
                Node {
                    id: id.clone(),
                    edits: 0,
                    first_unit: None,
                    attributes,
                    children: Vec::new(),
                },
                &at,
            )?;

            Ok(id)
        })?;

        Ok(id)
    }

    /// Replaces the node's attributes, its type among them when `retype` allows it. A node the
    /// published schema keeps to the reviewers stays theirs, and a number it counts in a unit
    /// keeps to what `check_unit` allows. A choice takes back the options it was published with,
    /// which its answers name, even once it has lost them, and one whose options went to an
    /// option set leaves them to one. The conditions on a number that is given another unit are
    /// counted in it. Like moving or removing a node, it returns the nodes whose conditions it left
    /// to complete, see `settle_conditions`, and drops what no longer can be filled in: see
    /// `settle_fills`.
    pub fn update_node(
        &mut self,
        id: &NodeId,
        mut attributes: NodeAttributes,
        published: Option<&Schema>,
    ) -> Result<Vec<NodeId>, SchemaError> {
        self.edit_against(published, |schema| {
            let node = node_mut(&mut schema.nodes, id)?;
            let published = published.and_then(|published| published.node(id));

            retype(
                node.attributes.kind.node_type(),
                attributes.kind.node_type(),
                published.map(|published| published.attributes.kind.node_type()),
            )?;

            if published.is_some_and(|published| published.attributes.audience.is_narrower_than(attributes.audience)) {
                return Err(SchemaError::AudienceWidened);
            }

            if let NodeKind::Integer { unit, .. } | NodeKind::Float { unit, .. } = attributes.kind {
                check_unit(unit, published.and_then(|published| published.attributes.kind.unit()))?;
            }

            let names_set = |node: &Node| node.attributes.kind.option_set().is_some();

            if attributes.kind.inline_options().is_some() && (names_set(node) || published.is_some_and(names_set)) {
                return Err(SchemaError::OptionsInSet);
            }

            attributes.trim();

            let mut known = node.option_ids();
            known.extend(published.map(Node::option_ids).unwrap_or_default());
            identify_options(&mut schema.next_id, &mut attributes.kind, &known)?;

            node.attributes = attributes;
            node.edits = node.edits.wrapping_add(1);

            Ok(())
        })
        .map(|((), incomplete)| incomplete)
    }

    /// Has each number that is counted in a unit for the first time keep it as its first unit:
    /// called on the schema that is being published.
    pub fn record_first_units(&mut self) {
        fn record(nodes: &mut [Node]) {
            for node in nodes {
                if node.first_unit.is_none() {
                    node.first_unit = node.attributes.kind.unit();
                }

                record(&mut node.children);
            }
        }

        record(&mut self.nodes);
    }

    /// Has the schema be that of a duplicate of its repository: its choices go by the sets of the
    /// duplicate, given by those they stand for, and none of its numbers was published yet.
    pub(super) fn become_duplicate(&mut self, sets: &HashMap<SetVersion, SetVersion>) {
        fn settle(nodes: &mut [Node], sets: &HashMap<SetVersion, SetVersion>) {
            for node in nodes {
                node.first_unit = None;

                if let Some(options) = node.attributes.kind.options_mut()
                    && let Some(copy) = options.set().and_then(|set| sets.get(&set))
                {
                    *options = copy.filling(options.fills().to_vec());
                }

                settle(&mut node.children, sets);
            }
        }

        settle(&mut self.nodes, sets);
    }

    /// Whether the first page was shown under a condition `before`, which it lost on becoming the
    /// first: see `open_first_page`.
    pub fn opened_first_page(&self, before: &Schema) -> bool {
        self.nodes
            .first()
            .filter(|first| first.attributes.condition.is_none())
            .and_then(|first| before.node(&first.id))
            .is_some_and(|former| former.attributes.condition.is_some())
    }

    /// Moves the node, with what it holds. It stays in the repetition it was created in, or out
    /// of any.
    pub fn move_node(&mut self, id: &NodeId, to: Position) -> Result<Vec<NodeId>, SchemaError> {
        self.edit(|schema| {
            let origin = schema.ancestors(id)?;
            let destination = match &to.parent {
                Some(parent) => schema
                    .lineage(parent)
                    .map_err(|_| SchemaError::ParentNotFound(parent.clone()))?,
                None => Vec::new(),
            };

            if destination.iter().any(|node| node.id == *id) {
                return Err(SchemaError::IntoItself);
            }

            if repetition(&origin) != repetition(&destination) {
                return Err(SchemaError::CrossesRepetition);
            }

            let (siblings, index) = locate(&mut schema.nodes, id)?;
            let node = siblings.remove(index);

            schema.insert(node, &to)
        })
        .map(|((), incomplete)| incomplete)
    }

    /// Removes the node, which it returns. `children` says what becomes of what it holds.
    pub fn remove_node(&mut self, id: &NodeId, children: Children) -> Result<(Node, Vec<NodeId>), SchemaError> {
        self.edit(|schema| {
            let (siblings, index) = locate(&mut schema.nodes, id)?;

            empty(siblings, index, children)?;

            Ok(siblings.remove(index))
        })
    }

    /// Checks that the node still holds as many nodes, at any depth, as whoever removes them with
    /// it was told: somebody may have added to it since.
    pub fn check_contents(&self, id: &NodeId, held: usize) -> Result<(), SchemaError> {
        match self.node(id) {
            Some(node) if count(&node.children) != held => Err(SchemaError::ContentsChanged),
            _ => Ok(()),
        }
    }

    /// Whether a choice that filled in a field `before` no longer does, though the form still has
    /// both: see `settle_fills`. `edited` is a choice whose fills were changed on purpose, with the
    /// fields it was to fill in from then on.
    pub fn lost_fills(&self, before: &Schema, edited: Option<(&NodeId, &[NodeId])>) -> bool {
        Placed::all(&self.nodes).iter().any(|placed| {
            let choice = placed.node;
            let is_lost =
                |field: &NodeId| self.node(field).is_some() && !choice.fills().iter().any(|fill| fill.node == *field);

            match edited {
                Some((id, asked)) if *id == choice.id => asked.iter().any(is_lost),
                _ => before
                    .node(&choice.id)
                    .is_some_and(|former| former.fills().iter().any(|fill| is_lost(&fill.node))),
            }
        })
    }

    /// Applies the change to a copy, which replaces the schema only if the change succeeds and
    /// leaves it valid. Along with what the change returns come the nodes whose conditions it
    /// left to complete.
    fn edit<T>(
        &mut self,
        change: impl FnOnce(&mut Schema) -> Result<T, SchemaError>,
    ) -> Result<(T, Vec<NodeId>), SchemaError> {
        self.edit_against(None, change)
    }

    /// Applies the change like `edit` does, for one that may give a node back what it was
    /// published with.
    fn edit_against<T>(
        &mut self,
        published: Option<&Schema>,
        change: impl FnOnce(&mut Schema) -> Result<T, SchemaError>,
    ) -> Result<(T, Vec<NodeId>), SchemaError> {
        let mut edited = self.clone();
        let outcome = change(&mut edited)?;

        narrow(&mut edited.nodes, Audience::Everyone);
        check(&edited.nodes)?;

        if count(&edited.nodes) > Self::MAX_NODES {
            return Err(SchemaError::TooManyNodes);
        }

        let mut incomplete = edited.settle_conditions(self)?;
        edited.open_first_page(&mut incomplete);
        let known: Vec<&Schema> = iter::once(&*self).chain(published).collect();
        edited.settle_fills(&known)?;

        if edited.size() > Self::MAX_SIZE {
            return Err(SchemaError::TooLarge);
        }

        *self = edited;

        Ok((outcome, incomplete))
    }

    /// Takes its condition from the first page, which has no field ahead of it to depend on: one that
    /// became the first has lost the sources of its rules already.
    fn open_first_page(&mut self, incomplete: &mut Vec<NodeId>) {
        let Some(first) = self.nodes.first_mut() else {
            return;
        };

        if first.attributes.condition.take().is_some() {
            first.edits = first.edits.wrapping_add(1);
            incomplete.retain(|id| *id != first.id);
        }
    }

    /// How many bytes the schema takes once written. One that can't be written is too large.
    fn size(&self) -> usize {
        serde_json::to_vec(self).map_or(usize::MAX, |written| written.len())
    }

    fn insert(&mut self, node: Node, at: &Position) -> Result<(), SchemaError> {
        let siblings = match &at.parent {
            None => &mut self.nodes,
            Some(parent) => {
                let parent =
                    node_mut(&mut self.nodes, parent).map_err(|_| SchemaError::ParentNotFound(parent.clone()))?;

                if !parent.attributes.kind.is_container() {
                    return Err(SchemaError::NotAContainer);
                }

                &mut parent.children
            }
        };

        let index = match &at.after {
            None => 0,
            Some(after) => {
                let after = siblings.iter().position(|sibling| sibling.id == *after);

                after.ok_or(SchemaError::NotASibling)? + 1
            }
        };

        siblings.insert(index, node);

        Ok(())
    }

    /// The nodes that lead to the node from the top of the schema, ending with the node itself.
    fn lineage(&self, id: &NodeId) -> Result<Vec<&Node>, SchemaError> {
        let mut lineage = Vec::new();

        if trace(&self.nodes, id, &mut lineage) {
            Ok(lineage)
        } else {
            Err(SchemaError::NodeNotFound(id.clone()))
        }
    }

    fn ancestors(&self, id: &NodeId) -> Result<Vec<&Node>, SchemaError> {
        let mut lineage = self.lineage(id)?;
        lineage.pop();

        Ok(lineage)
    }
}

impl Node {
    fn option_ids(&self) -> Vec<OptionId> {
        let options = self.attributes.kind.inline_options().unwrap_or_default();

        options.iter().map(|item| item.option.id.clone()).collect()
    }
}

impl Audience {
    fn is_narrower_than(self, other: Audience) -> bool {
        self == Audience::Reviewers && other == Audience::Everyone
    }
}

impl NodeAttributes {
    /// Takes the space from around the texts as they come in. A description left blank is none.
    fn trim(&mut self) {
        trim(&mut self.label);

        if let Some(description) = &mut self.description {
            trim(description);
        }
        self.description.take_if(|description| description.is_empty());

        self.kind.trim();
    }

    fn check(&self) -> Result<(), SchemaError> {
        if self.label.is_empty() {
            return Err(SchemaError::BlankLabel);
        }

        if self.kind == NodeKind::Page && self.audience != Audience::Everyone {
            return Err(SchemaError::PageForReviewers);
        }

        if self.read_only {
            self.check_read_only()?;
        }

        self.kind.check()
    }

    fn check_read_only(&self) -> Result<(), SchemaError> {
        if !self.kind.node_type().reads_cells() {
            return Err(SchemaError::ReadOnlyType);
        }

        if self.audience != Audience::Everyone {
            return Err(SchemaError::ReadOnlyForReviewers);
        }

        match self.kind.has_rules() {
            true => Err(SchemaError::ReadOnlyWithRules),
            false => Ok(()),
        }
    }
}

impl NodeKind {
    /// The largest integer a browser's numbers hold exactly, which the bounds go through.
    pub const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

    /// The most characters a text can be let have.
    pub const MAX_TEXT_LENGTH: u32 = 100_000;

    /// The most rows a repetition holds, deleted ones aside.
    pub const MAX_ROWS: usize = 100;

    /// The most rows a draft, a correction or a review adds to a repetition, deleted ones included:
    /// those are kept, with what was written in them, for as long as it is open.
    pub const MAX_ADDED_ROWS: u64 = 1_000;

    /// Takes the space from around the texts of the options, and the seconds from a moment.
    fn trim(&mut self) {
        if let NodeKind::DateTime { min, max, .. } = self {
            for bound in [min, max].into_iter().flatten() {
                *bound = bound.date().at(bound.hour(), bound.minute(), 0, 0);
            }
        }

        self.inline_options_mut()
            .into_iter()
            .flatten()
            .for_each(|item| item.option.trim());
    }

    /// The options of a choice, wherever they are kept.
    pub fn options(&self) -> Option<&ChoiceOptions> {
        match self {
            NodeKind::Choice { options, .. } | NodeKind::ChoiceList { options, .. } => Some(options),
            _ => None,
        }
    }

    fn options_mut(&mut self) -> Option<&mut ChoiceOptions> {
        match self {
            NodeKind::Choice { options, .. } | NodeKind::ChoiceList { options, .. } => Some(options),
            _ => None,
        }
    }

    /// Gives a choice the options, in place of those it has. Nothing else takes any.
    pub fn set_options(&mut self, options: ChoiceOptions) {
        if let Some(current) = self.options_mut() {
            *current = options;
        }
    }

    /// The options a choice lists itself, whether it takes one of them or several.
    pub fn inline_options(&self) -> Option<&[FillingOption]> {
        match self.options()? {
            ChoiceOptions::Inline { items, .. } => Some(items),
            ChoiceOptions::OptionSet { .. } => None,
        }
    }

    /// The option set that keeps the options of a choice that doesn't list them itself, at the
    /// version the choice goes by.
    pub fn option_set(&self) -> Option<SetVersion> {
        self.options()?.set()
    }

    fn inline_options_mut(&mut self) -> Option<&mut Vec<FillingOption>> {
        match self.options_mut()? {
            ChoiceOptions::Inline { items, .. } => Some(items),
            ChoiceOptions::OptionSet { .. } => None,
        }
    }

    /// Whether the number has no more decimals than a decimal number keeps.
    pub fn keeps_decimals(number: f64) -> bool {
        // A number is written the shortest way that reads back as itself, and without an exponent.
        let written = number.to_string();

        written
            .split_once('.')
            .is_none_or(|(_, decimals)| decimals.len() <= Schema::MAX_DECIMALS)
    }

    /// Whether a decimal number can be bounded by the number, which is no further than an integer
    /// can be.
    pub fn is_in_range(number: f64) -> bool {
        number.abs() <= Self::MAX_SAFE_INTEGER as f64
    }

    /// Whether a browser reads the date as it is written: its year is one of our era, in four
    /// digits.
    pub fn is_date_in_range(date: civil::Date) -> bool {
        (1..=9999).contains(&date.year())
    }

    /// What a number is counted in, when it is counted in anything.
    pub fn unit(&self) -> Option<Unit> {
        match self {
            NodeKind::Integer { unit, .. } | NodeKind::Float { unit, .. } => *unit,
            _ => None,
        }
    }

    /// Whether the field has to be answered, which a switch is by being on.
    pub fn is_required(&self) -> bool {
        match self {
            NodeKind::Text { required, .. }
            | NodeKind::TextLong { required, .. }
            | NodeKind::Integer { required, .. }
            | NodeKind::Float { required, .. }
            | NodeKind::Date { required, .. }
            | NodeKind::DateTime { required, .. }
            | NodeKind::Boolean { required }
            | NodeKind::Choice { required, .. }
            | NodeKind::ChoiceList { required, .. } => *required,
            NodeKind::Page
            | NodeKind::Section
            | NodeKind::Repetition
            | NodeKind::FieldSet
            | NodeKind::Notice { .. } => false,
        }
    }

    /// Whether anything is asked of the answer to the field: that there is one, or what it can be.
    fn has_rules(&self) -> bool {
        let is_limited = match self {
            NodeKind::Text { max_length, .. } | NodeKind::TextLong { max_length, .. } => max_length.is_some(),
            NodeKind::Integer { positive, min, max, .. } => *positive || min.is_some() || max.is_some(),
            NodeKind::Float { positive, min, max, .. } => *positive || min.is_some() || max.is_some(),
            NodeKind::Date { past, min, max, .. } => *past || min.is_some() || max.is_some(),
            NodeKind::DateTime { past, min, max, .. } => *past || min.is_some() || max.is_some(),
            _ => false,
        };

        self.is_required() || is_limited
    }

    pub fn is_container(&self) -> bool {
        matches!(
            self,
            NodeKind::Page | NodeKind::Section | NodeKind::Repetition | NodeKind::FieldSet
        )
    }

    /// Whether it is something to fill in, rather than what holds or explains the fields.
    pub fn is_field(&self) -> bool {
        self.node_type().is_field()
    }

    /// Whether an application has something for it: a field, or a repetition, which it has
    /// rows for.
    pub fn is_fillable(&self) -> bool {
        self.is_field() || *self == NodeKind::Repetition
    }

    pub fn node_type(&self) -> NodeType {
        match self {
            NodeKind::Page => NodeType::Page,
            NodeKind::Section => NodeType::Section,
            NodeKind::Repetition => NodeType::Repetition,
            NodeKind::FieldSet => NodeType::FieldSet,
            NodeKind::Notice { .. } => NodeType::Notice,
            NodeKind::Text { .. } => NodeType::Text,
            NodeKind::TextLong { .. } => NodeType::TextLong,
            NodeKind::Integer { .. } => NodeType::Integer,
            NodeKind::Float { .. } => NodeType::Float,
            NodeKind::Date { .. } => NodeType::Date,
            NodeKind::DateTime { .. } => NodeType::DateTime,
            NodeKind::Boolean { .. } => NodeType::Boolean,
            NodeKind::Choice { .. } => NodeType::Choice,
            NodeKind::ChoiceList { .. } => NodeType::ChoiceList,
        }
    }

    fn check(&self) -> Result<(), SchemaError> {
        if let Some(options) = self.inline_options() {
            return check_options(options);
        }

        match self {
            NodeKind::Text {
                max_length: Some(length),
                ..
            }
            | NodeKind::TextLong {
                max_length: Some(length),
                ..
            } if !(1..=Self::MAX_TEXT_LENGTH).contains(length) => Err(SchemaError::MaxLengthOutOfRange),
            NodeKind::Integer { positive, min, max, .. } => {
                let is_safe = |bound: &i64| bound.unsigned_abs() <= Self::MAX_SAFE_INTEGER;

                check_bounds(min, max, is_safe)?;
                check_positive(*positive, min, max)
            }
            NodeKind::Float { positive, min, max, .. } => {
                check_bounds(min, max, |bound| Self::is_in_range(*bound))?;
                check_positive(*positive, min, max)?;

                if !min.iter().chain(max).all(|bound| Self::keeps_decimals(*bound)) {
                    return Err(SchemaError::TooManyDecimals);
                }

                Ok(())
            }
            NodeKind::Date { min, max, .. } => check_bounds(min, max, |date| Self::is_date_in_range(*date)),
            NodeKind::DateTime { min, max, .. } => {
                check_bounds(min, max, |moment| Self::is_date_in_range(moment.date()))
            }
            _ => Ok(()),
        }
    }
}

impl NodeType {
    pub const ALL: [NodeType; 14] = [
        NodeType::Page,
        NodeType::Section,
        NodeType::Repetition,
        NodeType::FieldSet,
        NodeType::Notice,
        NodeType::Text,
        NodeType::TextLong,
        NodeType::Integer,
        NodeType::Float,
        NodeType::Date,
        NodeType::DateTime,
        NodeType::Boolean,
        NodeType::Choice,
        NodeType::ChoiceList,
    ];

    pub fn is_field(self) -> bool {
        !matches!(
            self,
            NodeType::Page | NodeType::Section | NodeType::Repetition | NodeType::FieldSet | NodeType::Notice
        )
    }

    /// Whether a node published with this type may be given the other one: the other type of its
    /// pair, or text, which any answer can be written as. The answers given to it are cast to it
    /// when their application moves to a later revision, if not always without loss. What a type
    /// can become never grows from one to the next it can become, so an answer is cast from the
    /// type it was given in to the latest at once.
    fn can_become(self, other: NodeType) -> bool {
        use NodeType::{
            Boolean, Choice, ChoiceList, Date, DateTime, FieldSet, Float, Integer, Notice, Page, Repetition, Section,
            Text, TextLong,
        };

        match self {
            Page | Section | Repetition | FieldSet | Notice => other == self,
            Text | TextLong => matches!(other, Text | TextLong),
            Integer | Float => matches!(other, Integer | Float | Text | TextLong),
            Date | DateTime => matches!(other, Date | DateTime | Text | TextLong),
            Choice | ChoiceList => matches!(other, Choice | ChoiceList | Text | TextLong),
            Boolean => matches!(other, Boolean | Text | TextLong),
        }
    }
}

impl ChoiceOption {
    /// Takes the space from around its texts as they come in. A value left blank is none.
    pub(in crate::models) fn trim(&mut self) {
        trim(&mut self.label);

        if let Some(value) = &mut self.value {
            trim(value);
        }
        self.value.take_if(|value| value.is_empty());
    }

    /// Checks that no two of the options come with the same id.
    pub(in crate::models) fn check_named_once<'a>(
        options: impl IntoIterator<Item = &'a ChoiceOption>,
    ) -> Result<(), SchemaError> {
        let mut named = HashSet::new();

        for option in options.into_iter().filter(|option| !option.id.is_unassigned()) {
            if !named.insert(&option.id) {
                return Err(SchemaError::DuplicateOption(option.id.clone()));
            }
        }

        Ok(())
    }

    /// Checks that each of the options has a label, and that they are told apart.
    pub(in crate::models) fn check_distinct<'a>(
        options: impl IntoIterator<Item = &'a ChoiceOption>,
    ) -> Result<(), SchemaError> {
        let mut distinct = Distinct::default();

        for (place, option) in (0..).zip(options) {
            if option.label.is_empty() {
                return Err(SchemaError::BlankOptionLabel);
            }

            let taken = distinct.take(place, &option.label, option.value.as_deref());

            taken.map_err(|alike| match alike {
                Alike::Label(_) => SchemaError::DuplicateOptionLabel(option.label.clone()),
                Alike::Value(_) => SchemaError::DuplicateOptionValue(option.value.clone().unwrap_or_default()),
            })?;
        }

        Ok(())
    }
}

impl Distinct {
    /// Takes an option among those the next ones are told from, unless it is like one of them.
    pub fn take(&mut self, place: u64, label: &str, value: Option<&str>) -> Result<(), Alike> {
        if let Some(&first) = self.labels.get(label) {
            return Err(Alike::Label(first));
        }

        if let Some(&first) = value.and_then(|value| self.values.get(value)) {
            return Err(Alike::Value(first));
        }

        self.labels.insert(label.to_owned(), place);
        self.values.extend(value.map(|value| (value.to_owned(), place)));

        Ok(())
    }
}

/// A node and where it is in its schema.
pub struct Placed<'a> {
    pub node: &'a Node,
    pub parent: Option<&'a NodeId>,
    /// The repetition that holds it, however deep in it the node is.
    pub repetition: Option<&'a NodeId>,
    path: Vec<&'a str>,
}

impl<'a> Placed<'a> {
    /// The nodes and what they hold, in the order of the schema.
    fn all(nodes: &'a [Node]) -> Vec<Placed<'a>> {
        let mut placed = Vec::new();
        Self::collect(nodes, None, None, &mut Vec::new(), &mut placed);

        placed
    }

    fn fillable(nodes: &'a [Node]) -> Vec<Fillable<'a>> {
        Self::all(nodes)
            .into_iter()
            .filter(|placed| placed.node.attributes.kind.is_fillable())
            .map(|placed| Fillable {
                id: &placed.node.id,
                path: placed.path,
                attributes: &placed.node.attributes,
                repetition: placed.repetition,
            })
            .collect()
    }

    fn collect(
        nodes: &'a [Node],
        parent: Option<&'a NodeId>,
        repetition: Option<&'a NodeId>,
        path: &mut Vec<&'a str>,
        placed: &mut Vec<Placed<'a>>,
    ) {
        for node in nodes {
            placed.push(Placed {
                node,
                parent,
                repetition,
                path: path.clone(),
            });

            let repetition = match node.attributes.kind {
                NodeKind::Repetition => Some(&node.id),
                _ => repetition,
            };

            path.push(&node.attributes.label);
            Self::collect(&node.children, Some(&node.id), repetition, path, placed);
            path.pop();
        }
    }
}

/// Checks the nodes at the top of a schema, which are its pages, and what they hold.
fn check(pages: &[Node]) -> Result<(), SchemaError> {
    for node in pages {
        if node.attributes.kind != NodeKind::Page {
            return Err(SchemaError::OutsidePage);
        }

        node.attributes.check()?;
        check_held(&node.children, 0, false)?;
    }

    Ok(())
}

/// Checks the nodes and what they hold, `sections` deep in sections and inside a repetition or not.
fn check_held(nodes: &[Node], sections: usize, repeated: bool) -> Result<(), SchemaError> {
    for node in nodes {
        node.attributes.check()?;

        match node.attributes.kind {
            NodeKind::Page => return Err(SchemaError::NestedPage),
            NodeKind::Section => {
                let max_depth = match repeated {
                    true => Schema::MAX_REPEATED_SECTION_DEPTH,
                    false => Schema::MAX_SECTION_DEPTH,
                };

                if sections == max_depth {
                    return Err(SchemaError::TooDeep);
                }

                check_held(&node.children, sections + 1, repeated)?;
            }
            NodeKind::Repetition => {
                if repeated {
                    return Err(SchemaError::NestedRepetition);
                }

                check_held(&node.children, 0, true)?;
            }
            NodeKind::FieldSet => {
                if node.children.iter().any(|held| held.attributes.kind.is_container()) {
                    return Err(SchemaError::ContainerInFieldSet);
                }

                check_held(&node.children, sections, repeated)?;
            }
            _ => {}
        }
    }

    Ok(())
}

/// How many nodes there are among the nodes and what they hold.
fn count(nodes: &[Node]) -> usize {
    nodes.iter().map(|node| 1 + count(&node.children)).sum()
}

/// Keeps to the reviewers what a node for the reviewers holds. A node this takes from everyone
/// counts as changed, so a form that was opened before doesn't give it back. It is no longer
/// read-only, which only a field for everyone is.
fn narrow(nodes: &mut [Node], audience: Audience) {
    for node in nodes {
        if audience.is_narrower_than(node.attributes.audience) {
            node.attributes.audience = audience;
            node.attributes.read_only = false;
            node.edits = node.edits.wrapping_add(1);
        }

        narrow(&mut node.children, node.attributes.audience);
    }
}

fn check_bounds<T: PartialOrd>(
    min: &Option<T>,
    max: &Option<T>,
    is_in_range: impl Fn(&T) -> bool,
) -> Result<(), SchemaError> {
    if !min.iter().chain(max).all(is_in_range) {
        return Err(SchemaError::BoundOutOfRange);
    }

    match (min, max) {
        (Some(min), Some(max)) if min > max => Err(SchemaError::MinAboveMax),
        _ => Ok(()),
    }
}

/// Refuses a negative bound to a number that has to be positive, which no answer could reach.
fn check_positive<T: PartialOrd + Default>(
    positive: bool,
    min: &Option<T>,
    max: &Option<T>,
) -> Result<(), SchemaError> {
    let is_negative = |bound: &Option<T>| positive && bound.as_ref().is_some_and(|bound| *bound < T::default());

    match (is_negative(min), is_negative(max)) {
        (false, false) => Ok(()),
        (min, max) => Err(SchemaError::NegativeBounds { min, max }),
    }
}

/// Checks the options a choice lists itself: there is one at least, and they are told apart.
fn check_options(options: &[FillingOption]) -> Result<(), SchemaError> {
    if options.is_empty() {
        return Err(SchemaError::NoOptions);
    }

    if options.len() > Schema::MAX_INLINE_OPTIONS {
        return Err(SchemaError::TooManyOptions);
    }

    ChoiceOption::check_distinct(options.iter().map(|item| &item.option))
}

fn trim(text: &mut String) {
    if text.trim().len() < text.len() {
        *text = text.trim().to_owned();
    }
}

/// The repetition the last of the nodes is in, or is.
fn repetition<'a>(lineage: &[&'a Node]) -> Option<&'a NodeId> {
    lineage
        .iter()
        .find(|node| node.attributes.kind == NodeKind::Repetition)
        .map(|node| &node.id)
}

/// Hands out the next of the schema's ids, which `next_id` counts.
fn take_id(next_id: &mut u64) -> Result<String, SchemaError> {
    let id = nth_id(*next_id).ok_or(SchemaError::OutOfIds)?;
    *next_id += 1;

    Ok(id)
}

/// Gives the new inline options of a choice their ids. An option that comes with one has to be
/// one of `known`, the options the node has or was published with.
fn identify_options(next_id: &mut u64, kind: &mut NodeKind, known: &[OptionId]) -> Result<(), SchemaError> {
    let Some(items) = kind.inline_options_mut() else {
        return Ok(());
    };

    check_known(items, known)?;

    for option in items.iter_mut().map(|item| &mut item.option) {
        if option.id.is_unassigned() {
            option.id = OptionId::from(take_id(next_id)?);
        }
    }

    Ok(())
}

/// Checks that each option that comes with an id comes with one of `known`, and with its own.
fn check_known(items: &[FillingOption], known: &[OptionId]) -> Result<(), SchemaError> {
    let options = || items.iter().map(|item| &item.option);

    for option in options().filter(|option| !option.id.is_unassigned()) {
        if !known.contains(&option.id) {
            return Err(SchemaError::UnknownOption(option.id.clone()));
        }
    }

    ChoiceOption::check_named_once(options())
}

fn trace<'a>(nodes: &'a [Node], id: &NodeId, lineage: &mut Vec<&'a Node>) -> bool {
    nodes.iter().any(|node| {
        lineage.push(node);

        let found = node.id == *id || trace(&node.children, id, lineage);
        if !found {
            lineage.pop();
        }

        found
    })
}

/// The node's place, to change it there: the nodes it is among, and its index among them.
fn locate<'a>(nodes: &'a mut Vec<Node>, id: &NodeId) -> Result<(&'a mut Vec<Node>, usize), SchemaError> {
    fn search<'a>(nodes: &'a mut Vec<Node>, id: &NodeId) -> Option<(&'a mut Vec<Node>, usize)> {
        match nodes.iter().position(|node| node.id == *id) {
            Some(index) => Some((nodes, index)),
            None => nodes.iter_mut().find_map(|node| search(&mut node.children, id)),
        }
    }

    search(nodes, id).ok_or_else(|| SchemaError::NodeNotFound(id.clone()))
}

fn node_mut<'a>(nodes: &'a mut Vec<Node>, id: &NodeId) -> Result<&'a mut Node, SchemaError> {
    let (siblings, index) = locate(nodes, id)?;

    Ok(&mut siblings[index])
}

/// Whether a node of the type `from` can be given the type `to`. Only a field changes its type,
/// to any other type of field while it is only in the draft, and to what its type in the
/// published schema can become once it is there, whatever it is by now.
fn retype(from: NodeType, to: NodeType, published: Option<NodeType>) -> Result<(), SchemaError> {
    if from == to {
        return Ok(());
    }

    if !from.is_field() || !to.is_field() {
        return Err(SchemaError::TypeChange);
    }

    match published {
        Some(published) if !published.can_become(to) => Err(SchemaError::RetypeNotAllowed),
        _ => Ok(()),
    }
}

/// Whether a number can be counted in the unit, or go without one. One that was published with a
/// unit keeps one that it converts to, as the answers it was given then do, whatever its unit is
/// by now. Any other number takes any unit, or none: a unit it is given is the one its answers
/// were counted in all along.
fn check_unit(unit: Option<Unit>, published: Option<Unit>) -> Result<(), SchemaError> {
    match (published, unit) {
        (None, _) => Ok(()),
        (Some(_), None) => Err(SchemaError::UnitRemoved),
        (Some(published), Some(unit)) if !published.converts_to(unit) => Err(SchemaError::UnitNotConvertible),
        (Some(_), Some(_)) => Ok(()),
    }
}

/// Takes from the node at the index what it holds, the way `children` says to. Lifting it leaves
/// the schema valid: what was a level deeper could be there.
fn empty(siblings: &mut Vec<Node>, index: usize, children: Children) -> Result<(), SchemaError> {
    let node = &mut siblings[index];

    if node.children.is_empty() {
        return Ok(());
    }

    match children {
        Children::Restrict => Err(SchemaError::NotEmpty),
        // It goes with the node, which is given back whole.
        Children::Remove => Ok(()),
        Children::Lift if node.attributes.kind == NodeKind::Repetition => Err(SchemaError::CrossesRepetition),
        Children::Lift if node.attributes.kind == NodeKind::Page => {
            let lifted = mem::take(&mut node.children);

            // Either way, it stays in the order it had in the schema.
            if let Some(previous) = siblings[..index].last_mut() {
                previous.children.extend(lifted);
            } else if let Some(next) = siblings.get_mut(index + 1) {
                next.children.splice(..0, lifted);
            } else {
                return Err(SchemaError::NoOtherPage);
            }

            Ok(())
        }
        Children::Lift => {
            let lifted = mem::take(&mut node.children);
            siblings.splice(index + 1..index + 1, lifted);

            Ok(())
        }
    }
}
