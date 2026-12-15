use std::collections::{HashMap, HashSet};

use serde_json::Value as Json;

use super::{Column, Condition, Constant, ParseError, Rule, RuleIssue, Scope};
use crate::models::schema::{Node, NodeId, Placed, Schema, SchemaError, node_mut};

impl Schema {
    /// Holds the conditions to the schema as a change left it, given the schema as it was
    /// `before`. A condition the change brought, with a new node or in place of the one a node
    /// had, is refused unless it is one that can be stored and the schema refuses nothing of
    /// it. One that was there loses what the schema now refuses of it, and its node counts as
    /// changed. The nodes this left with a condition to complete are returned: all of them but
    /// those that only lost an option among several, which no answer could be any longer.
    pub(in crate::models::schema) fn settle_conditions(&mut self, before: &Schema) -> Result<Vec<NodeId>, SchemaError> {
        let mut were = HashMap::new();
        conditions(&before.nodes, &mut were);

        let placed = Placed::all(&self.nodes);
        let mut repaired = Vec::new();

        for (index, Placed { node, .. }) in placed.iter().enumerate() {
            let Some(condition) = &node.attributes.condition else {
                continue;
            };
            let scope = Scope::at(&placed, index);

            if were.get(&node.id) == Some(&condition) {
                let mut condition = condition.clone();

                if condition.repair(&scope) {
                    let is_incomplete = condition.check(&scope).is_err();

                    repaired.push((node.id.clone(), condition, is_incomplete));
                }
            } else {
                condition.read_back().map_err(SchemaError::ConditionMalformed)?;

                let mut issues = condition.check(&scope).err().unwrap_or_default();
                issues.retain(|issue| !issue.issue.is_hole());

                if !issues.is_empty() {
                    return Err(SchemaError::ConditionRefused(issues));
                }
            }
        }

        let mut incomplete = Vec::new();

        for (id, condition, is_incomplete) in repaired {
            let node = node_mut(&mut self.nodes, &id)?;

            node.attributes.condition = Some(condition);
            node.edits = node.edits.wrapping_add(1);

            if is_incomplete {
                incomplete.push(id);
            }
        }

        Ok(incomplete)
    }

    /// The nodes whose conditions refer to the node or to what it holds, apart from those it
    /// holds: the ones that removing it with what it holds would leave to complete.
    pub fn dependents_of(&self, id: &NodeId) -> Result<Vec<&NodeId>, SchemaError> {
        let node = self.node(id).ok_or_else(|| SchemaError::NodeNotFound(id.clone()))?;
        let mut removed = HashSet::new();
        with_held(node, &mut removed);

        let refers = |condition: &Condition| {
            let mut sources = condition.sources().into_iter();

            sources.any(|Column::Node(source)| removed.contains(source))
        };

        Ok(Placed::all(&self.nodes)
            .into_iter()
            .map(|placed| placed.node)
            .filter(|node| !removed.contains(&node.id))
            .filter(|node| node.attributes.condition.as_ref().is_some_and(refers))
            .map(|node| &node.id)
            .collect())
    }
}

impl Condition {
    /// Takes from the condition what the scope and the types of its sources refuse of it, and
    /// tells whether there was anything to take. What is left only lacks what was taken.
    fn repair(&mut self, scope: &Scope<'_>) -> bool {
        match self {
            Condition::All(operands) | Condition::Any(operands) => {
                let repaired: Vec<bool> = operands.iter_mut().map(|operand| operand.repair(scope)).collect();

                repaired.contains(&true)
            }
            Condition::Rule(rule) => rule.repair(scope),
        }
    }

    /// Checks that the condition is written as one that is read back: what is stored has to be.
    fn read_back(&self) -> Result<(), ParseError> {
        let written = serde_json::to_value(self).unwrap_or(Json::Null);

        Condition::parse(&written).map(|_| ())
    }
}

impl Rule {
    /// Takes what is refused of the rule, one thing after the other until nothing is: a source
    /// it can't refer to, an operator its source doesn't take, along with its values, which
    /// were that operator's, values that are not of the type of its source, and options its
    /// source doesn't have.
    fn repair(&mut self, scope: &Scope<'_>) -> bool {
        let mut repaired = false;

        while let Some(refused) = self.refused(scope) {
            match refused {
                RuleIssue::SourceOutOfScope => self.source = None,
                RuleIssue::OperatorNotApplicable => {
                    self.operator = None;
                    self.values.clear();
                }
                RuleIssue::ValueMismatch => self.values.clear(),
                RuleIssue::UnknownOption { option } => {
                    self.values
                        .retain(|value| !matches!(value, Constant::Text(id) if *id == option));
                }
                RuleIssue::NoSource | RuleIssue::NoOperator | RuleIssue::NoValue => break,
            }

            repaired = true;
        }

        repaired
    }

    fn refused(&self, scope: &Scope<'_>) -> Option<RuleIssue> {
        let issues = self.resolve(scope).err()?;

        issues.into_iter().find(|issue| !issue.is_hole())
    }
}

/// The condition of each of the nodes that has one, and of each of those they hold.
fn conditions<'a>(nodes: &'a [Node], found: &mut HashMap<&'a NodeId, &'a Condition>) {
    for node in nodes {
        if let Some(condition) = &node.attributes.condition {
            found.insert(&node.id, condition);
        }

        conditions(&node.children, found);
    }
}

/// The node and all it holds, by their ids.
fn with_held<'a>(node: &'a Node, found: &mut HashSet<&'a NodeId>) {
    found.insert(&node.id);

    for held in &node.children {
        with_held(held, found);
    }
}
