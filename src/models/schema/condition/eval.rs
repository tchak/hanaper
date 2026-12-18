use std::cmp::Ordering;
use std::collections::HashMap;

use laravel::time::civil;

use super::Column;
use crate::models::schema::{NodeId, OptionId};

/// A condition that lacks nothing and fits the schema it was checked against: see
/// `Condition::check`. Only this is evaluated, which is why evaluating never fails.
#[derive(Clone, Debug, PartialEq)]
pub enum Resolved {
    All(Vec<Resolved>),
    Any(Vec<Resolved>),
    Test(Test),
}

/// A rule, resolved: what a column has to be.
#[derive(Clone, Debug, PartialEq)]
pub struct Test {
    pub column: Column,
    pub predicate: Predicate,
}

/// What an answer has to be. The negative ones are predicates of their own rather than the
/// others denied: like them, they hold of no answer that isn't there.
#[derive(Clone, Debug, PartialEq)]
pub enum Predicate {
    Blank,
    Present,
    Number(Comparison, f64),
    Boolean(bool),
    OneOf(Vec<OptionId>),
    NoneOf(Vec<OptionId>),
    Includes(OptionId),
    Excludes(OptionId),
    Date(Comparison, civil::Date),
    DateTime(Comparison, civil::DateTime),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comparison {
    Eq,
    NotEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
}

/// What was answered to a field.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Boolean(bool),
    Choice(OptionId),
    Choices(Vec<OptionId>),
    Date(civil::Date),
    DateTime(civil::DateTime),
}

/// The answers a condition is evaluated against. A column has none when its field was left
/// blank, when it is hidden, and when the form never asked for it.
pub trait Values {
    fn value(&self, column: &Column) -> Option<Value>;
}

impl Resolved {
    pub fn holds(&self, values: &impl Values) -> bool {
        match self {
            Resolved::All(operands) => operands.iter().all(|operand| operand.holds(values)),
            Resolved::Any(operands) => operands.iter().any(|operand| operand.holds(values)),
            Resolved::Test(test) => {
                let answer = values.value(&test.column).filter(|value| !value.is_blank());

                test.predicate.holds(answer.as_ref())
            }
        }
    }
}

impl Predicate {
    /// How many values it holds an answer against.
    pub(super) fn size(&self) -> usize {
        match self {
            Predicate::OneOf(options) | Predicate::NoneOf(options) => options.len(),
            _ => 1,
        }
    }

    /// Whether the answer is what it has to be. No answer loses: only `Blank` holds of none,
    /// and nothing else holds of an answer of another type than it was resolved for.
    fn holds(&self, answer: Option<&Value>) -> bool {
        let Some(answer) = answer else {
            return matches!(self, Predicate::Blank);
        };

        match (self, answer) {
            (Predicate::Blank, _) => false,
            (Predicate::Present, _) => true,
            (Predicate::Number(comparison, to), Value::Number(number)) => number
                .partial_cmp(to)
                .is_some_and(|ordering| comparison.holds(ordering)),
            (Predicate::Boolean(expected), Value::Boolean(boolean)) => boolean == expected,
            (Predicate::OneOf(options), Value::Choice(option)) => options.contains(option),
            (Predicate::NoneOf(options), Value::Choice(option)) => !options.contains(option),
            (Predicate::Includes(option), Value::Choices(options)) => options.contains(option),
            (Predicate::Excludes(option), Value::Choices(options)) => !options.contains(option),
            (Predicate::Date(comparison, to), Value::Date(date)) => comparison.holds(date.cmp(to)),
            (Predicate::DateTime(comparison, to), Value::DateTime(moment)) => comparison.holds(moment.cmp(to)),
            _ => false,
        }
    }
}

impl Comparison {
    /// Whether it holds of two values that compare this way.
    fn holds(self, ordering: Ordering) -> bool {
        match self {
            Comparison::Eq => ordering.is_eq(),
            Comparison::NotEq => ordering.is_ne(),
            Comparison::Lt => ordering.is_lt(),
            Comparison::LtEq => ordering.is_le(),
            Comparison::Gt => ordering.is_gt(),
            Comparison::GtEq => ordering.is_ge(),
        }
    }
}

impl Value {
    /// Whether it is as good as no answer: a text of spaces, or none of the options.
    pub fn is_blank(&self) -> bool {
        match self {
            Value::Text(text) => text.trim().is_empty(),
            Value::Choices(options) => options.is_empty(),
            _ => false,
        }
    }
}

impl Values for HashMap<NodeId, Value> {
    fn value(&self, column: &Column) -> Option<Value> {
        match column {
            Column::Node(id) => self.get(id).cloned(),
        }
    }
}
