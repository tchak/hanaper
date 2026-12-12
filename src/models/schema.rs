use std::collections::HashSet;
use std::fmt;
use std::mem;

use laravel::db;
use laravel::errors::Status;
use laravel::str::Uuid;
use laravel::{Enum, Newtype};
use serde::{Deserialize, Serialize};

/// The form a revision of a repository asks for: a tree of sections, repetitions, notices and
/// fields. A schema is only changed through its mutations, each of which either leaves it valid
/// or leaves it as it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
pub struct Schema {
    version: u32,
    /// How many ids were handed out. It follows the schema from revision to revision and into a
    /// duplicate of its repository, so an id is never handed out twice, even once its node is gone.
    next_id: u32,
    nodes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    /// How many times its attributes were changed. It tells a change prepared from the node as
    /// it is from one prepared from what it was: see `check_edits`.
    #[serde(default)]
    pub edits: u32,
    #[serde(flatten)]
    pub attributes: NodeAttributes,
    /// Only a section or a repetition has any.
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
    #[serde(flatten)]
    pub kind: NodeKind,
}

/// Who a node is for. What a node for the reviewers holds is for them too, wherever it goes
/// from there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    Section,
    /// A block the applicant fills in as many times as needed.
    Repetition,
    /// An explanation or a warning, which its description words.
    Notice {
        level: NoticeLevel,
    },
    Text {
        required: bool,
        max_length: Option<u32>,
    },
    Integer {
        required: bool,
        min: Option<i64>,
        max: Option<i64>,
    },
    Float {
        required: bool,
        min: Option<f64>,
        max: Option<f64>,
    },
    Boolean {
        required: bool,
    },
    Choice {
        required: bool,
        options: ChoiceOptions,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum NoticeLevel {
    #[default]
    Info,
    Warning,
}

/// A short list of options is written in the schema. A long one is a list of its own, which the
/// schema only names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum ChoiceOptions {
    Inline { items: Vec<ChoiceOption> },
    List { list_id: Uuid },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceOption {
    /// Left out for a new option, which the schema then gives one.
    #[serde(default)]
    pub id: OptionId,
    pub label: String,
    /// What an answer is known by outside the form, where the label doesn't do.
    #[serde(default)]
    pub value: Option<String>,
}

/// Names a node within its repository: the same node keeps its id from revision to revision and
/// in a duplicate of the repository.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct NodeId(String);

/// Names an option of a choice, the way a `NodeId` names a node.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct OptionId(String);

/// Where a node goes: first in its parent, or right after one of the parent's children.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Position {
    /// None for the top of the schema.
    pub parent: Option<NodeId>,
    pub after: Option<NodeId>,
}

/// What becomes of the nodes a section or a repetition holds when it is removed or retyped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Children {
    /// The node has to be empty.
    #[default]
    Restrict,
    /// They go with it.
    Remove,
    /// They leave it for its parent, where they take its place or follow it. Those of a
    /// repetition can't: they would leave the repetition.
    Lift,
}

/// Why a schema refused a change. One that comes of what the schema has become meanwhile is a
/// conflict; one that comes of the attributes a node was given is theirs to correct.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error, Status)]
pub enum SchemaError {
    #[error("There is no node `{0}` in the schema.")]
    #[status(404)]
    NodeNotFound(NodeId),
    #[error("Only a section or a repetition can hold other nodes.")]
    #[status(409)]
    NotAContainer,
    #[error("The node to come after is not where the node is going.")]
    #[status(409)]
    NotASibling,
    #[error("A node can't be moved into itself.")]
    #[status(409)]
    IntoItself,
    #[error("A node can't be moved into or out of a repetition.")]
    #[status(409)]
    CrossesRepetition,
    #[error("A repetition can't hold another repetition.")]
    #[status(409)]
    NestedRepetition,
    #[error("Sections can be nested 3 levels deep, and 1 level deep in a repetition.")]
    #[status(409)]
    TooDeep,
    #[error("A schema can hold {max} nodes.", max = Schema::MAX_NODES)]
    #[status(409)]
    TooManyNodes,
    #[error("The node has been changed since its properties were opened. Open them again to change it as it is now.")]
    #[status(409)]
    NodeChanged,
    #[error("Updating a node can't change its type.")]
    #[status(409)]
    TypeChange,
    #[error("The node still holds other nodes.")]
    #[status(409)]
    NotEmpty,
    #[error("A node that has been published can't become this type.")]
    #[status(409)]
    RetypeNotAllowed,
    #[error("A node that has been published for the reviewers only can't be opened to everyone.")]
    #[status(409)]
    AudienceWidened,
    #[error("A node needs a label.")]
    #[status(422)]
    BlankLabel,
    #[error("A maximum length has to be at least 1.")]
    #[status(422)]
    ZeroMaxLength,
    #[error("A minimum can't be above the maximum.")]
    #[status(422)]
    MinAboveMax,
    #[error("A minimum or maximum is out of range.")]
    #[status(422)]
    BoundOutOfRange,
    #[error("A decimal number can have {max} decimals at most.", max = Schema::MAX_DECIMALS)]
    #[status(422)]
    TooManyDecimals,
    #[error("An option needs a label.")]
    #[status(422)]
    BlankOptionLabel,
    #[error("Two options of a choice can't share the label `{0}`.")]
    #[status(422)]
    DuplicateOptionLabel(String),
    #[error("An option's value can't be blank.")]
    #[status(422)]
    BlankOptionValue,
    #[error("Two options of a choice can't share the value `{0}`.")]
    #[status(422)]
    DuplicateOptionValue(String),
    #[error("A choice needs at least one option.")]
    #[status(422)]
    NoOptions,
    #[error("A choice can list {max} options itself.", max = Schema::MAX_INLINE_OPTIONS)]
    #[status(422)]
    TooManyOptions,
    #[error("The option `{0}` is not one of the node's options.")]
    #[status(409)]
    UnknownOption(OptionId),
    #[error("The option `{0}` is listed twice.")]
    #[status(409)]
    DuplicateOption(OptionId),
    #[error("The schema has no ids left.")]
    #[status(409)]
    OutOfIds,
}

impl Schema {
    pub const MAX_SECTION_DEPTH: usize = 3;
    pub const MAX_REPEATED_SECTION_DEPTH: usize = 1;
    /// How many nodes a schema holds in all, which keeps a change to it and a page of it light.
    pub const MAX_NODES: usize = 500;
    pub const MAX_INLINE_OPTIONS: usize = 100;
    /// How many decimals a decimal number keeps, wherever the schema holds one or asks for one.
    pub const MAX_DECIMALS: usize = 3;

    const VERSION: u32 = 1;

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        find(&self.nodes, id)
    }

    /// Refuses a change prepared from the node as it was after so many changes to its attributes,
    /// once they have changed again: it would undo what it never saw.
    pub fn check_edits(&self, id: &NodeId, edits: u32) -> Result<(), SchemaError> {
        match self.find(id)?.edits == edits {
            true => Ok(()),
            false => Err(SchemaError::NodeChanged),
        }
    }

    pub fn add_node(&mut self, mut attributes: NodeAttributes, at: Position) -> Result<NodeId, SchemaError> {
        self.edit(|schema| {
            let id = NodeId(schema.next_id()?);

            attributes.trim();
            schema.identify_options(&mut attributes.kind, &[])?;
            schema.insert(
                Node {
                    id: id.clone(),
                    edits: 0,
                    attributes,
                    children: Vec::new(),
                },
                &at,
            )?;

            Ok(id)
        })
    }

    /// Replaces the node's attributes. Its type stays: see `retype_node`. A node the published
    /// schema keeps to the reviewers stays theirs.
    pub fn update_node(
        &mut self,
        id: &NodeId,
        mut attributes: NodeAttributes,
        published: Option<&Schema>,
    ) -> Result<(), SchemaError> {
        self.edit(|schema| {
            let node = schema.find(id)?;

            if !node.attributes.kind.is_same_type(&attributes.kind) {
                return Err(SchemaError::TypeChange);
            }

            let published = published.and_then(|published| published.node(id));
            if published.is_some_and(|published| published.attributes.audience.is_narrower_than(attributes.audience)) {
                return Err(SchemaError::AudienceWidened);
            }

            let options = node.option_ids();
            attributes.trim();
            schema.identify_options(&mut attributes.kind, &options)?;
            let node = schema.find_mut(id)?;
            node.attributes = attributes;
            node.edits = node.edits.wrapping_add(1);

            Ok(())
        })
    }

    /// Gives the node another type, keeping its id, label, description and place. What it holds
    /// doesn't follow it to another type: `children` says what becomes of it. A node of the
    /// published schema is held to what its published type may become, whatever it is by now.
    pub fn retype_node(
        &mut self,
        id: &NodeId,
        mut kind: NodeKind,
        children: Children,
        published: Option<&Schema>,
    ) -> Result<(), SchemaError> {
        self.edit(|schema| {
            let node = schema.find(id)?;
            let is_retyped = !node.attributes.kind.is_same_type(&kind);

            let published = published.and_then(|published| published.node(id));
            if published.is_some_and(|published| !published.attributes.kind.can_become(&kind)) {
                return Err(SchemaError::RetypeNotAllowed);
            }

            let options = node.option_ids();
            kind.trim();
            schema.identify_options(&mut kind, &options)?;

            let (siblings, index) = schema.locate(id)?;
            if is_retyped {
                empty(siblings, index, children)?;
            }
            siblings[index].attributes.kind = kind;
            siblings[index].edits = siblings[index].edits.wrapping_add(1);

            Ok(())
        })
    }

    /// Moves the node, with what it holds. It stays in the repetition it was created in, or out
    /// of any.
    pub fn move_node(&mut self, id: &NodeId, to: Position) -> Result<(), SchemaError> {
        self.edit(|schema| {
            let origin = schema.ancestors(id)?;
            let destination = match &to.parent {
                Some(parent) => schema.lineage(parent)?,
                None => Vec::new(),
            };

            if destination.iter().any(|node| node.id == *id) {
                return Err(SchemaError::IntoItself);
            }

            if repetition(&origin) != repetition(&destination) {
                return Err(SchemaError::CrossesRepetition);
            }

            let (siblings, index) = schema.locate(id)?;
            let node = siblings.remove(index);

            schema.insert(node, &to)
        })
    }

    /// Removes the node. `children` says what becomes of what it holds.
    pub fn remove_node(&mut self, id: &NodeId, children: Children) -> Result<Node, SchemaError> {
        let (siblings, index) = self.locate(id)?;

        if children != Children::Remove {
            empty(siblings, index, children)?;
        }

        Ok(siblings.remove(index))
    }

    /// Applies the change to a copy, which replaces the schema only if the change succeeds and
    /// leaves it valid.
    fn edit<T>(&mut self, change: impl FnOnce(&mut Schema) -> Result<T, SchemaError>) -> Result<T, SchemaError> {
        let mut edited = self.clone();
        let outcome = change(&mut edited)?;

        narrow(&mut edited.nodes, Audience::Everyone);
        check(&edited.nodes, 0, false)?;

        if count(&edited.nodes) > Self::MAX_NODES {
            return Err(SchemaError::TooManyNodes);
        }

        *self = edited;

        Ok(outcome)
    }

    fn insert(&mut self, node: Node, at: &Position) -> Result<(), SchemaError> {
        let siblings = match &at.parent {
            None => &mut self.nodes,
            Some(parent) => {
                let parent = self.find_mut(parent)?;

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

    /// Gives the new inline options of a choice their ids. An option that comes with one has to
    /// be one of `known`, the options the node already has.
    fn identify_options(&mut self, kind: &mut NodeKind, known: &[OptionId]) -> Result<(), SchemaError> {
        let NodeKind::Choice {
            options: ChoiceOptions::Inline { items },
            ..
        } = kind
        else {
            return Ok(());
        };

        let mut kept = HashSet::new();

        for item in items {
            if item.id.is_unassigned() {
                item.id = OptionId(self.next_id()?);
            } else if !known.contains(&item.id) {
                return Err(SchemaError::UnknownOption(item.id.clone()));
            } else if !kept.insert(&item.id) {
                return Err(SchemaError::DuplicateOption(item.id.clone()));
            }
        }

        Ok(())
    }

    fn next_id(&mut self) -> Result<String, SchemaError> {
        let id = nth_id(self.next_id).ok_or(SchemaError::OutOfIds)?;
        self.next_id += 1;

        Ok(id)
    }

    fn find(&self, id: &NodeId) -> Result<&Node, SchemaError> {
        self.node(id).ok_or_else(|| SchemaError::NodeNotFound(id.clone()))
    }

    fn find_mut(&mut self, id: &NodeId) -> Result<&mut Node, SchemaError> {
        find_mut(&mut self.nodes, id).ok_or_else(|| SchemaError::NodeNotFound(id.clone()))
    }

    /// The node's place: the nodes it is among, and its index there.
    fn locate(&mut self, id: &NodeId) -> Result<(&mut Vec<Node>, usize), SchemaError> {
        locate(&mut self.nodes, id).ok_or_else(|| SchemaError::NodeNotFound(id.clone()))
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

impl Default for Schema {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            next_id: 0,
            nodes: Vec::new(),
        }
    }
}

impl Node {
    fn option_ids(&self) -> Vec<OptionId> {
        match &self.attributes.kind {
            NodeKind::Choice {
                options: ChoiceOptions::Inline { items },
                ..
            } => items.iter().map(|item| item.id.clone()).collect(),
            _ => Vec::new(),
        }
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

        self.kind.check()
    }
}

impl NodeKind {
    /// The largest integer a browser's numbers hold exactly, which the bounds go through.
    pub const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

    fn trim(&mut self) {
        let NodeKind::Choice {
            options: ChoiceOptions::Inline { items },
            ..
        } = self
        else {
            return;
        };

        for item in items {
            trim(&mut item.label);
            if let Some(value) = &mut item.value {
                trim(value);
            }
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

    pub fn is_container(&self) -> bool {
        matches!(self, NodeKind::Section | NodeKind::Repetition)
    }

    pub fn is_same_type(&self, other: &NodeKind) -> bool {
        mem::discriminant(self) == mem::discriminant(other)
    }

    /// Whether a node published with this type may be given the other one. So far it can only
    /// keep its type, or come back to it.
    fn can_become(&self, other: &NodeKind) -> bool {
        self.is_same_type(other)
    }

    fn check(&self) -> Result<(), SchemaError> {
        match self {
            NodeKind::Text {
                max_length: Some(0), ..
            } => Err(SchemaError::ZeroMaxLength),
            NodeKind::Integer { min, max, .. } => {
                let is_safe = |bound: &i64| bound.unsigned_abs() <= Self::MAX_SAFE_INTEGER;

                check_bounds(min, max, is_safe)
            }
            NodeKind::Float { min, max, .. } => {
                check_bounds(min, max, |bound| bound.is_finite())?;

                if !min.iter().chain(max).all(|bound| Self::keeps_decimals(*bound)) {
                    return Err(SchemaError::TooManyDecimals);
                }

                Ok(())
            }
            NodeKind::Choice {
                options: ChoiceOptions::Inline { items },
                ..
            } => {
                if items.is_empty() {
                    return Err(SchemaError::NoOptions);
                }

                if items.len() > Schema::MAX_INLINE_OPTIONS {
                    return Err(SchemaError::TooManyOptions);
                }

                let labels = items.iter().map(|item| item.label.as_str());
                let values = items.iter().filter_map(|item| item.value.as_deref());

                check_distinct(labels, SchemaError::BlankOptionLabel, SchemaError::DuplicateOptionLabel)?;
                check_distinct(values, SchemaError::BlankOptionValue, SchemaError::DuplicateOptionValue)
            }
            _ => Ok(()),
        }
    }
}

impl NodeId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl OptionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn is_unassigned(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for OptionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Checks the nodes and what they hold, `sections` deep in sections and inside a repetition or not.
fn check(nodes: &[Node], sections: usize, repeated: bool) -> Result<(), SchemaError> {
    for node in nodes {
        node.attributes.check()?;

        match node.attributes.kind {
            NodeKind::Section => {
                let max_depth = match repeated {
                    true => Schema::MAX_REPEATED_SECTION_DEPTH,
                    false => Schema::MAX_SECTION_DEPTH,
                };

                if sections == max_depth {
                    return Err(SchemaError::TooDeep);
                }

                check(&node.children, sections + 1, repeated)?;
            }
            NodeKind::Repetition => {
                if repeated {
                    return Err(SchemaError::NestedRepetition);
                }

                check(&node.children, 0, true)?;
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

/// Keeps to the reviewers what a node for the reviewers holds.
fn narrow(nodes: &mut [Node], audience: Audience) {
    for node in nodes {
        if audience == Audience::Reviewers {
            node.attributes.audience = audience;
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

fn trim(text: &mut String) {
    if text.trim().len() < text.len() {
        *text = text.trim().to_owned();
    }
}

/// Checks that none of the texts is blank or there twice.
fn check_distinct<'a>(
    texts: impl Iterator<Item = &'a str>,
    blank: SchemaError,
    duplicate: impl Fn(String) -> SchemaError,
) -> Result<(), SchemaError> {
    let mut seen = HashSet::new();

    for text in texts {
        if text.is_empty() {
            return Err(blank);
        }

        if !seen.insert(text) {
            return Err(duplicate(text.to_owned()));
        }
    }

    Ok(())
}

/// The repetition the last of the nodes is in, or is.
fn repetition<'a>(lineage: &[&'a Node]) -> Option<&'a NodeId> {
    lineage
        .iter()
        .find(|node| node.attributes.kind == NodeKind::Repetition)
        .map(|node| &node.id)
}

fn find<'a>(nodes: &'a [Node], id: &NodeId) -> Option<&'a Node> {
    nodes.iter().find_map(|node| match node.id == *id {
        true => Some(node),
        false => find(&node.children, id),
    })
}

fn find_mut<'a>(nodes: &'a mut [Node], id: &NodeId) -> Option<&'a mut Node> {
    nodes.iter_mut().find_map(|node| match node.id == *id {
        true => Some(node),
        false => find_mut(&mut node.children, id),
    })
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

fn locate<'a>(nodes: &'a mut Vec<Node>, id: &NodeId) -> Option<(&'a mut Vec<Node>, usize)> {
    match nodes.iter().position(|node| node.id == *id) {
        Some(index) => Some((nodes, index)),
        None => nodes.iter_mut().find_map(|node| locate(&mut node.children, id)),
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
        Children::Remove => {
            node.children.clear();

            Ok(())
        }
        Children::Lift if node.attributes.kind == NodeKind::Repetition => Err(SchemaError::CrossesRepetition),
        Children::Lift => {
            let lifted = mem::take(&mut node.children);
            siblings.splice(index + 1..index + 1, lifted);

            Ok(())
        }
    }
}

const ID_ALPHABET: &[u8; 30] = b"0123456789bcdfghjkmnpqrstvwxyz";
const ID_LETTERS: &[u8] = ID_ALPHABET.split_at(10).1;
/// A letter, then four letters or digits.
const ID_SPACE: u64 = 20 * 30u64.pow(4);
/// Shares no factor with the size of the space, so stepping by it reaches every id once.
const ID_STRIDE: u64 = 10_012_151;
const ID_OFFSET: u64 = 5_436_563;

/// The id for the nth one handed out: `jqbms`, `z2574`, `qdzvh`… They are numbered in a fixed
/// order that looks like none, so the stride and the offset can never change. The leading letter
/// keeps an id from being read as a number.
fn nth_id(sequence: u32) -> Option<String> {
    let sequence = u64::from(sequence);

    if sequence >= ID_SPACE {
        return None;
    }

    let mut rest = (sequence * ID_STRIDE + ID_OFFSET) % ID_SPACE;
    let mut id = [0; 5];

    for character in id[1..].iter_mut().rev() {
        *character = ID_ALPHABET[(rest % 30) as usize];
        rest /= 30;
    }
    id[0] = ID_LETTERS[rest as usize];

    Some(id.into_iter().map(char::from).collect())
}
