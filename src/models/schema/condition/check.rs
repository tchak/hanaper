use laravel::lang;
use laravel::time::civil;
use serde::Serialize;

use super::eval::{Comparison, Predicate, Resolved, Test};
use super::{Column, Condition, Constant, Operator, Rule, ValueType};
use crate::models::schema::{Audience, Node, NodeId, NodeKind, OptionId, Placed, Schema, SchemaError};

/// The fields a condition on a node may refer to, in the order of the schema: those ahead of
/// the node that are filled in once, and, for a node in a repetition, those ahead of it in the
/// repetition, which are filled in for the same row. A field of another repetition is neither:
/// none of its rows speaks for the others. A node for everyone doesn't depend on a field for
/// the reviewers, which its applicant never sees.
#[derive(Clone, Debug, PartialEq)]
pub struct Scope<'a> {
    sources: Vec<&'a Node>,
}

/// What keeps a condition from being resolved, and for which of its rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ConditionIssue {
    /// The place of the rule among the conditions of each `and` or `or` that leads to it, from
    /// 0. Empty for a rule on its own.
    pub rule: Vec<usize>,
    #[serde(flatten)]
    pub issue: RuleIssue,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "issue", rename_all = "snake_case")]
pub enum RuleIssue {
    #[error("{}", lang::get!("The rule has no source."))]
    NoSource,
    #[error("{}", lang::get!("The rule has no operator."))]
    NoOperator,
    #[error("{}", lang::get!("The rule has no value."))]
    NoValue,
    /// The source is not a field the condition may refer to: see `Scope`.
    #[error("{}", lang::get!("The source of the rule is not a field the element can depend on."))]
    SourceOutOfScope,
    /// The operator is not one the type of the source takes.
    #[error("{}", lang::get!("The operator of the rule is not one its source takes."))]
    OperatorNotApplicable,
    /// A value is not written the way the type of the source takes it.
    #[error("{}", lang::get!("The value of the rule is not one its source can have."))]
    ValueMismatch,
    /// A value is not one of the options of the source.
    #[error("{}", lang::get!("`:option` is not an option of the source of the rule.", option = .option))]
    UnknownOption { option: String },
}

impl Schema {
    /// What a condition on the node may refer to.
    pub fn condition_scope(&self, target: &NodeId) -> Result<Scope<'_>, SchemaError> {
        let placed = Placed::all(&self.nodes);
        let index = placed
            .iter()
            .position(|placed| placed.node.id == *target)
            .ok_or_else(|| SchemaError::NodeNotFound(target.clone()))?;

        Ok(Scope::at(&placed, index))
    }
}

impl<'a> Scope<'a> {
    /// What a condition may refer to on the node at the index among those of its schema, which
    /// are in its order.
    pub(in crate::models::schema) fn at(placed: &[Placed<'a>], index: usize) -> Self {
        let target = &placed[index];

        let sources = placed[..index]
            .iter()
            .filter(|source| source.node.attributes.kind.is_field())
            .filter(|source| source.repetition.is_none() || source.repetition == target.repetition)
            .filter(|source| {
                let audience = source.node.attributes.audience;

                !audience.is_narrower_than(target.node.attributes.audience)
            })
            .map(|source| source.node)
            .collect();

        Scope { sources }
    }

    /// What a condition that routes applications may refer to: the fields for everyone that are
    /// filled in once and whose answers are compared to something. A text, of which a condition
    /// only tells whether it is there, routes nothing.
    pub(in crate::models::schema) fn for_routing(placed: &[Placed<'a>]) -> Self {
        let is_compared = |node: &Node| {
            node.attributes
                .kind
                .node_type()
                .value_type()
                .is_some_and(ValueType::is_compared)
        };

        let sources = placed
            .iter()
            .filter(|source| source.repetition.is_none())
            .map(|source| source.node)
            .filter(|node| node.attributes.audience == Audience::Everyone && is_compared(node))
            .collect();

        Scope { sources }
    }

    pub fn sources(&self) -> &[&'a Node] {
        &self.sources
    }

    pub(super) fn source(&self, column: &Column) -> Option<&'a Node> {
        let Column::Node(id) = column;

        self.sources.iter().find(|source| source.id == *id).copied()
    }
}

impl RuleIssue {
    /// Whether the rule only lacks something, which a condition in the making may, rather than
    /// holds something the schema refuses.
    pub fn is_hole(&self) -> bool {
        matches!(self, RuleIssue::NoSource | RuleIssue::NoOperator | RuleIssue::NoValue)
    }
}

impl Condition {
    /// Resolves the condition for a node that may refer to the scope, or tells all that keeps
    /// it from being: what its rules lack, and what in them the scope and the types of their
    /// sources refuse.
    pub fn check(&self, scope: &Scope<'_>) -> Result<Resolved, Vec<ConditionIssue>> {
        let mut issues = Vec::new();
        let resolved = self.resolve(scope, &mut Vec::new(), &mut issues);

        resolved.ok_or(issues)
    }

    fn resolve(&self, scope: &Scope<'_>, path: &mut Vec<usize>, issues: &mut Vec<ConditionIssue>) -> Option<Resolved> {
        let (group, operands): (fn(Vec<Resolved>) -> Resolved, _) = match self {
            Condition::All(operands) => (Resolved::All, operands),
            Condition::Any(operands) => (Resolved::Any, operands),
            Condition::Rule(rule) => {
                return match rule.resolve(scope) {
                    Ok(test) => Some(Resolved::Test(test)),
                    Err(found) => {
                        issues.extend(found.into_iter().map(|issue| ConditionIssue {
                            rule: path.clone(),
                            issue,
                        }));

                        None
                    }
                };
            }
        };

        let mut resolved = Vec::with_capacity(operands.len());

        // Every operand is gone through, whatever the others came to, for all the issues to be told.
        for (index, operand) in operands.iter().enumerate() {
            path.push(index);
            resolved.push(operand.resolve(scope, path, issues));
            path.pop();
        }

        resolved.into_iter().collect::<Option<Vec<_>>>().map(group)
    }
}

impl Rule {
    pub(super) fn resolve(&self, scope: &Scope<'_>) -> Result<Test, Vec<RuleIssue>> {
        let source = match &self.source {
            None => Err(RuleIssue::NoSource),
            Some(column) => match scope.source(column) {
                Some(node) => Ok((column, node)),
                None => Err(RuleIssue::SourceOutOfScope),
            },
        };
        let operator = self.operator.ok_or(RuleIssue::NoOperator);

        if let (Ok((column, node)), Ok(operator)) = (&source, &operator) {
            let predicate = predicate(*operator, &node.attributes.kind, &self.values).map_err(|issue| vec![issue])?;

            return Ok(Test {
                column: (*column).clone(),
                predicate,
            });
        }

        // Without its source there is no telling what the values of a rule are, only whether
        // it has any.
        let lacks_values = operator.as_ref().is_ok_and(|operator| self.lacks_values(*operator));
        let no_value = lacks_values.then_some(RuleIssue::NoValue);

        Err(source.err().into_iter().chain(operator.err()).chain(no_value).collect())
    }

    fn lacks_values(&self, operator: Operator) -> bool {
        self.values.len() < *operator.values().start()
    }
}

/// What the operator and the values ask of an answer to a source of the kind.
fn predicate(operator: Operator, source: &NodeKind, values: &[Constant]) -> Result<Predicate, RuleIssue> {
    let applies = |value_type: &ValueType| value_type.operators().contains(&operator);
    let Some(value_type) = source.node_type().value_type().filter(applies) else {
        return Err(RuleIssue::OperatorNotApplicable);
    };

    if values.len() < *operator.values().start() {
        return Err(RuleIssue::NoValue);
    }

    let comparison = operator.comparison().ok_or(RuleIssue::OperatorNotApplicable);
    let options = || {
        values
            .iter()
            .map(|value| option(source, value))
            .collect::<Result<Vec<_>, _>>()
    };

    match (operator, value_type, values) {
        (Operator::Blank, _, _) => Ok(Predicate::Blank),
        (Operator::Present, _, _) => Ok(Predicate::Present),
        (_, ValueType::Number, [Constant::Number(number)]) if is_countable(*number) => {
            Ok(Predicate::Number(comparison?, *number))
        }
        (Operator::Eq, ValueType::Boolean, [Constant::Boolean(boolean)]) => Ok(Predicate::Boolean(*boolean)),
        (Operator::Eq | Operator::In, ValueType::Choice, _) => options().map(Predicate::OneOf),
        (Operator::NotEq | Operator::NotIn, ValueType::Choice, _) => options().map(Predicate::NoneOf),
        (Operator::Includes, ValueType::Choices, [value]) => option(source, value).map(Predicate::Includes),
        (Operator::Excludes, ValueType::Choices, [value]) => option(source, value).map(Predicate::Excludes),
        (_, ValueType::Date, [Constant::Text(value)]) => Ok(Predicate::Date(comparison?, date(value)?)),
        (_, ValueType::DateTime, [Constant::Text(value)]) => Ok(Predicate::DateTime(comparison?, moment(value)?)),
        _ => Err(RuleIssue::ValueMismatch),
    }
}

/// Whether a rule can compare answers to the number: one that a browser's numbers hold exactly, with
/// no more decimals than a decimal number keeps. Any other wouldn't be counted in another unit as
/// it is.
pub(super) fn is_countable(number: f64) -> bool {
    NodeKind::is_in_range(number) && NodeKind::keeps_decimals(number)
}

/// The option of a choice a value names.
fn option(source: &NodeKind, value: &Constant) -> Result<OptionId, RuleIssue> {
    let Constant::Text(id) = value else {
        return Err(RuleIssue::ValueMismatch);
    };

    // The options of an option set are not the schema's to know: the id is taken as it is, and
    // one that names none of them is one no answer has. See `Schema::forget_set_options`.
    let is_known = source
        .inline_options()
        .is_none_or(|options| options.iter().any(|item| item.option.id.as_str() == id));

    match is_known {
        true => Ok(OptionId::from(id.clone())),
        false => Err(RuleIssue::UnknownOption { option: id.clone() }),
    }
}

/// The date a value writes out, as `2024-05-10` and no other way.
fn date(value: &str) -> Result<civil::Date, RuleIssue> {
    let date: Option<civil::Date> = value.parse().ok();

    date.filter(|date| date.to_string() == value && NodeKind::is_date_in_range(*date))
        .ok_or(RuleIssue::ValueMismatch)
}

/// The date and the time a value writes out, as `2024-05-10T14:30` and no other way: a time is
/// told to the minute, as the answers are.
fn moment(value: &str) -> Result<civil::DateTime, RuleIssue> {
    let moment: Option<civil::DateTime> = value.parse().ok();

    moment
        .filter(|moment| moment.to_string() == format!("{value}:00") && NodeKind::is_date_in_range(moment.date()))
        .ok_or(RuleIssue::ValueMismatch)
}

impl Operator {
    pub(super) fn comparison(self) -> Option<Comparison> {
        match self {
            Operator::Eq => Some(Comparison::Eq),
            Operator::NotEq => Some(Comparison::NotEq),
            Operator::Lt => Some(Comparison::Lt),
            Operator::LtEq => Some(Comparison::LtEq),
            Operator::Gt => Some(Comparison::Gt),
            Operator::GtEq => Some(Comparison::GtEq),
            _ => None,
        }
    }
}
