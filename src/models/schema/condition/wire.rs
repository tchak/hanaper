use laravel::lang;
use std::fmt;
use std::str::FromStr;

use serde::de::Error as _;
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value as Json;

use super::{Column, Condition, Constant, Operator, Rule};
use crate::models::schema::NodeKind;

/// Why what was written is not a condition, and where: a condition in the making is one, so
/// this is a mistake in the writing rather than something left to fill in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParseError {
    /// The place of what is wrong in each of the lists that lead to it, from 0. Empty for the
    /// condition as a whole.
    pub path: Vec<usize>,
    pub reason: Malformed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum Malformed {
    #[error("{}", lang::get!("A condition is written as a list."))]
    NotAList,
    #[error("{}", lang::get!("A rule is written as its operator, its source, then its values."))]
    ShortRule,
    #[error("{}", lang::get!("`and` and `or` take at least one condition."))]
    EmptyGroup,
    #[error("{}", lang::get!("`and` and `or` can't hold another `and` or `or`."))]
    TooDeep,
    #[error("{}", lang::get!("A condition can hold :max rules.", max = Condition::MAX_RULES))]
    TooManyRules,
    #[error("{}", lang::get!("An operator is written as one of :operators, or as `null` until it is chosen.", operators = operators()))]
    UnknownOperator,
    #[error("{}", lang::get!("A source is written as `node:` followed by the id of a node, or as `null` until it is chosen."))]
    UnknownColumn,
    #[error("{}", lang::get!("A value is written as a number, as `true` or `false`, or as a text."))]
    NotAValue,
    #[error("{}", lang::get!("A value can be :max characters long.", max = Condition::MAX_VALUE_LENGTH))]
    ValueTooLong,
    #[error("{}", lang::get!("The operator doesn't take that many values."))]
    TooManyValues,
    #[error("{}", lang::get!("Values come with an operator."))]
    ValuesWithoutOperator,
}

impl fmt::Display for ParseError {
    /// The reason, and where it is found when not in the condition as a whole, the way JSON
    /// points to a value: `/2/1`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            return self.reason.fmt(formatter);
        }

        let pointer: String = self.path.iter().map(|index| format!("/{index}")).collect();

        formatter.write_str(&lang::get!(
            ":reason See `:pointer`.",
            reason = self.reason,
            pointer = pointer
        ))
    }
}

impl std::error::Error for ParseError {}

impl Condition {
    /// Reads a condition from the lists it is written as. Nothing is read into it that it
    /// wouldn't be written back as.
    pub fn parse(written: &Json) -> Result<Condition, ParseError> {
        Reader::default().condition(written, 0)
    }
}

/// Reads a condition, keeping track of where it is in the lists and of how many rules it read.
#[derive(Default)]
struct Reader {
    path: Vec<usize>,
    rules: usize,
}

impl Reader {
    fn condition(&mut self, written: &Json, depth: usize) -> Result<Condition, ParseError> {
        let Json::Array(items) = written else {
            return Err(self.error(Malformed::NotAList));
        };

        let group = match items.first().and_then(Json::as_str) {
            Some("and") => Condition::All,
            Some("or") => Condition::Any,
            _ => return self.rule(items).map(Condition::Rule),
        };

        if depth == Condition::MAX_GROUP_DEPTH {
            return Err(self.error(Malformed::TooDeep));
        }

        if items.len() == 1 {
            return Err(self.error(Malformed::EmptyGroup));
        }

        let mut operands = Vec::with_capacity(items.len() - 1);

        for (index, item) in items.iter().enumerate().skip(1) {
            self.path.push(index);
            operands.push(self.condition(item, depth + 1)?);
            self.path.pop();
        }

        Ok(group(operands))
    }

    fn rule(&mut self, items: &[Json]) -> Result<Rule, ParseError> {
        let [operator, source, values @ ..] = items else {
            return Err(self.error(Malformed::ShortRule));
        };

        self.rules += 1;
        if self.rules > Condition::MAX_RULES {
            return Err(self.error(Malformed::TooManyRules));
        }

        let operator: Option<Operator> = self.chosen(0, operator, Malformed::UnknownOperator)?;
        let source = self.chosen(1, source, Malformed::UnknownColumn)?;

        let takes = match operator {
            Some(operator) => *operator.values().end(),
            None if values.is_empty() => 0,
            None => return Err(self.error(Malformed::ValuesWithoutOperator)),
        };

        if values.len() > takes {
            return Err(self.error(Malformed::TooManyValues));
        }

        let values = values.iter().enumerate().map(|(index, value)| {
            match value {
                Json::Number(number) => number.as_f64().map(Constant::Number).ok_or(Malformed::NotAValue),
                Json::Bool(boolean) => Ok(Constant::Boolean(*boolean)),
                Json::String(text) if text.chars().count() > Condition::MAX_VALUE_LENGTH => {
                    Err(Malformed::ValueTooLong)
                }
                Json::String(text) => Ok(Constant::Text(text.clone())),
                _ => Err(Malformed::NotAValue),
            }
            .map_err(|reason| self.error_at(index + 2, reason))
        });

        Ok(Rule {
            operator,
            source,
            values: values.collect::<Result<_, _>>()?,
        })
    }

    /// The operator or the source of a rule, which is written as `null` until it is chosen.
    fn chosen<T: FromStr>(&self, index: usize, written: &Json, unknown: Malformed) -> Result<Option<T>, ParseError> {
        match written {
            Json::Null => Ok(None),
            Json::String(name) => name.parse().map(Some).map_err(|_| self.error_at(index, unknown)),
            _ => Err(self.error_at(index, unknown)),
        }
    }

    fn error(&self, reason: Malformed) -> ParseError {
        ParseError {
            path: self.path.clone(),
            reason,
        }
    }

    fn error_at(&self, index: usize, reason: Malformed) -> ParseError {
        let mut error = self.error(reason);
        error.path.push(index);

        error
    }
}

impl Serialize for Condition {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (name, operands) = match self {
            Condition::All(operands) => ("and", operands),
            Condition::Any(operands) => ("or", operands),
            Condition::Rule(rule) => return rule.serialize(serializer),
        };

        let mut list = serializer.serialize_seq(Some(operands.len() + 1))?;
        list.serialize_element(name)?;
        for operand in operands {
            list.serialize_element(operand)?;
        }

        list.end()
    }
}

impl<'de> Deserialize<'de> for Condition {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let written = Json::deserialize(deserializer)?;

        Condition::parse(&written).map_err(D::Error::custom)
    }
}

impl Serialize for Rule {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut list = serializer.serialize_seq(Some(self.values.len() + 2))?;
        list.serialize_element(&self.operator)?;
        list.serialize_element(&self.source.as_ref().map(Column::to_string))?;
        for value in &self.values {
            list.serialize_element(value)?;
        }

        list.end()
    }
}

impl Serialize for Column {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl Serialize for Operator {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.symbol())
    }
}

impl Serialize for Constant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            // A whole number is written as one, so a condition reads back as it was written.
            Constant::Number(number) if is_whole(*number) => serializer.serialize_i64(*number as i64),
            Constant::Number(number) => serializer.serialize_f64(*number),
            Constant::Boolean(boolean) => serializer.serialize_bool(*boolean),
            Constant::Text(text) => serializer.serialize_str(text),
        }
    }
}

fn is_whole(number: f64) -> bool {
    number.fract() == 0.0 && number.abs() <= NodeKind::MAX_SAFE_INTEGER as f64
}

fn operators() -> String {
    let symbols: Vec<String> = Operator::ALL.iter().map(|operator| format!("`{operator}`")).collect();

    symbols.join(", ")
}
