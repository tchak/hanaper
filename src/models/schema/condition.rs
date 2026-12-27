use std::fmt;
use std::ops::RangeInclusive;
use std::str::FromStr;

use laravel::db;
use serde::Serialize;

use super::{NodeId, NodeType, Schema};

mod check;
mod eval;
mod possible;
mod repair;
mod solver;
mod wire;

pub use check::{ConditionIssue, RuleIssue, Scope};
pub use eval::{Comparison, Predicate, Resolved, Test, Value, Values};
pub use possible::Possible;
pub use repair::SetOption;
pub(super) use solver::Solver;
pub use solver::{Contradiction, NeverHolds, OtherRule, Unmet};
pub use wire::{Malformed, ParseError};

/// When a node is shown: as long as its condition holds. It is written as lists, the operator
/// first: `["or", [">=", "node:jqbms", 18], ["blank?", "node:z2574"]]`. A condition knows nothing
/// of a schema, and one in the making may lack parts of its rules: `check` tells what it lacks
/// and what a schema refuses of it, and resolves the one that passes into what is evaluated.
#[derive(Clone, Debug, PartialEq, db::Json)]
pub enum Condition {
    /// Holds when all of them do: `and`.
    All(Vec<Condition>),
    /// Holds when any of them does: `or`.
    Any(Vec<Condition>),
    Rule(Rule),
}

/// What a condition asks of one column: `["in", "node:qdzvh", "b3k9m", "tr8u2"]`. One in the
/// making lacks its operator, its source or its values.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub operator: Option<Operator>,
    pub source: Option<Column>,
    /// What the operator holds the source against, as they are written: the type of the source
    /// tells what they are.
    pub values: Vec<Constant>,
}

/// What a rule looks at. Written as a string, `node:` followed by the node's id: the columns
/// every application has, such as its state, will be written as their names.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Node(NodeId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Operator {
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    /// The choice is one of the values.
    In,
    NotIn,
    /// The value is one of the choices.
    Includes,
    Excludes,
    Blank,
    Present,
}

/// A value as a rule writes it. An option of a choice is written as its id, a date as
/// `2024-05-10`, and a date and a time as `2024-05-10T14:30`.
#[derive(Clone, Debug, PartialEq)]
pub enum Constant {
    Number(f64),
    Boolean(bool),
    Text(String),
}

/// What the answers to a field are, as far as conditions go: the two types of numbers are one,
/// and so are the two types of texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueType {
    Text,
    Number,
    Boolean,
    Choice,
    Choices,
    Date,
    #[serde(rename = "datetime")]
    DateTime,
}

impl Condition {
    /// How deep `and` and `or` nest: for now a condition is one of them over rules, or a rule
    /// on its own.
    pub const MAX_GROUP_DEPTH: usize = 1;
    pub const MAX_RULES: usize = 20;
    /// How many values a rule takes at most: as many as a choice lists options.
    pub const MAX_VALUES: usize = Schema::MAX_INLINE_OPTIONS;
    /// How long a value written as a text is at most.
    pub const MAX_VALUE_LENGTH: usize = 100;

    /// The columns its rules look at, in its order, each as often as it is looked at.
    pub fn sources(&self) -> Vec<&Column> {
        match self {
            Condition::All(operands) | Condition::Any(operands) => {
                operands.iter().flat_map(Condition::sources).collect()
            }
            Condition::Rule(rule) => rule.source.iter().collect(),
        }
    }
}

impl Operator {
    pub const ALL: [Operator; 12] = [
        Operator::Eq,
        Operator::NotEq,
        Operator::Lt,
        Operator::LtEq,
        Operator::Gt,
        Operator::GtEq,
        Operator::In,
        Operator::NotIn,
        Operator::Includes,
        Operator::Excludes,
        Operator::Blank,
        Operator::Present,
    ];

    /// How it is written.
    pub fn symbol(self) -> &'static str {
        match self {
            Operator::Eq => "=",
            Operator::NotEq => "!=",
            Operator::Lt => "<",
            Operator::LtEq => "<=",
            Operator::Gt => ">",
            Operator::GtEq => ">=",
            Operator::In => "in",
            Operator::NotIn => "not-in",
            Operator::Includes => "includes",
            Operator::Excludes => "excludes",
            Operator::Blank => "blank?",
            Operator::Present => "present?",
        }
    }

    /// How many values it takes. A rule with fewer is still in the making, and one with more is
    /// not a rule.
    pub fn values(self) -> RangeInclusive<usize> {
        match self {
            Operator::Blank | Operator::Present => 0..=0,
            Operator::In | Operator::NotIn => 1..=Condition::MAX_VALUES,
            _ => 1..=1,
        }
    }
}

impl fmt::Display for Operator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.symbol())
    }
}

impl FromStr for Operator {
    type Err = ();

    fn from_str(symbol: &str) -> Result<Self, Self::Err> {
        Operator::ALL
            .into_iter()
            .find(|operator| operator.symbol() == symbol)
            .ok_or(())
    }
}

impl fmt::Display for Column {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Column::Node(id) => write!(formatter, "node:{id}"),
        }
    }
}

impl FromStr for Column {
    type Err = ();

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name.strip_prefix("node:") {
            Some(id) if !id.is_empty() => Ok(Column::Node(NodeId::from(id.to_owned()))),
            _ => Err(()),
        }
    }
}

impl ValueType {
    pub const ALL: [ValueType; 7] = [
        ValueType::Text,
        ValueType::Number,
        ValueType::Boolean,
        ValueType::Choice,
        ValueType::Choices,
        ValueType::Date,
        ValueType::DateTime,
    ];

    /// The operators a rule takes on a source of the type. Any answer is there or not; a text
    /// is nothing more to a condition.
    pub fn operators(self) -> &'static [Operator] {
        use Operator::*;

        match self {
            ValueType::Text => &[Blank, Present],
            ValueType::Number => &[Eq, NotEq, Lt, LtEq, Gt, GtEq, Blank, Present],
            // A boolean is false until it is switched on: it is never blank, unless it is hidden.
            ValueType::Boolean => &[Eq],
            ValueType::Choice => &[Eq, NotEq, In, NotIn, Blank, Present],
            ValueType::Choices => &[Includes, Excludes, Blank, Present],
            ValueType::Date | ValueType::DateTime => &[Eq, Lt, LtEq, Gt, GtEq, Blank, Present],
        }
    }
}

impl ValueType {
    /// Whether a rule can hold an answer of the type against something, rather than only tell
    /// whether there is one.
    pub fn is_compared(self) -> bool {
        self.operators()
            .iter()
            .any(|operator| !matches!(operator, Operator::Blank | Operator::Present))
    }
}

impl NodeType {
    /// What the answers to a node of the type are to a condition, for a field: nothing else is
    /// answered.
    pub fn value_type(self) -> Option<ValueType> {
        match self {
            NodeType::Page | NodeType::Section | NodeType::Repetition | NodeType::FieldSet | NodeType::Notice => None,
            NodeType::Text | NodeType::TextLong => Some(ValueType::Text),
            NodeType::Integer | NodeType::Float => Some(ValueType::Number),
            NodeType::Boolean => Some(ValueType::Boolean),
            NodeType::Choice => Some(ValueType::Choice),
            NodeType::ChoiceList => Some(ValueType::Choices),
            NodeType::Date => Some(ValueType::Date),
            NodeType::DateTime => Some(ValueType::DateTime),
        }
    }
}
