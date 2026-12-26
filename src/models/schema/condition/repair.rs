use std::collections::{HashMap, HashSet};

use serde_json::Value as Json;

use super::check::is_countable;
use super::{Column, Comparison, Condition, Constant, ParseError, Rule, RuleIssue, Scope};
use crate::models::schema::{
    Node, NodeId, NodeKind, OptionId, Placed, Schema, SchemaError, SetVersion, Unit, node_mut,
};

/// An option of an option set, as a rule on a choice that names the set names it.
pub type SetOption = (SetVersion, OptionId);

impl Schema {
    /// Holds the conditions to the schema as a change left it, given the schema as it was
    /// `before`. A condition the change brought, with a new node or in place of the one a node
    /// had, is refused unless it is one that can be stored and the schema refuses nothing of
    /// it. One that was there loses what the schema now refuses of it, and counts its numbers in
    /// the units their sources now have; its node then counts as changed. The nodes this left with
    /// a condition to complete are returned: those that lack more than they did, which taking an
    /// option among several, that no answer could be any longer, doesn't lead to.
    pub(in crate::models::schema) fn settle_conditions(&mut self, before: &Schema) -> Result<Vec<NodeId>, SchemaError> {
        let mut were = HashMap::new();
        conditions(&before.nodes, &mut were);

        let units = before.units();
        let placed = Placed::all(&self.nodes);
        let mut settled = Vec::new();

        for (index, Placed { node, .. }) in placed.iter().enumerate() {
            let Some(condition) = &node.attributes.condition else {
                continue;
            };
            let scope = Scope::at(&placed, index);

            if were.get(&node.id) == Some(&condition) {
                let mut condition = condition.clone();
                let holes = condition.holes(&scope);

                let repaired = condition.repair(&scope);
                let recounted = condition.recount(&scope, &units);

                if repaired || recounted {
                    let is_incomplete = condition.holes(&scope) > holes;

                    settled.push((node.id.clone(), condition, is_incomplete));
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

        for (id, condition, is_incomplete) in settled {
            let node = node_mut(&mut self.nodes, &id)?;

            node.attributes.condition = Some(condition);
            node.edits = node.edits.wrapping_add(1);

            if is_incomplete {
                incomplete.push(id);
            }
        }

        Ok(incomplete)
    }

    /// The options of option sets the conditions name. A schema takes them as they are written,
    /// not knowing what a set holds: whoever does holds the conditions to it with
    /// `forget_set_options`.
    pub fn set_options_named(&self) -> HashSet<SetOption> {
        let sets = self.sets_by_choice();
        let mut named = HashSet::new();

        for placed in Placed::all(&self.nodes) {
            if let Some(condition) = &placed.node.attributes.condition {
                condition.name_set_options(&sets, &mut named);
            }
        }

        named
    }

    /// Takes from the conditions those of the options that they name, which their option sets
    /// don't have. A node that loses any counts as changed, and those left with a condition to
    /// complete are returned, as a change to the schema returns them.
    pub fn forget_set_options(&mut self, gone: &HashSet<SetOption>) -> Vec<NodeId> {
        if gone.is_empty() {
            return Vec::new();
        }

        let sets = self.sets_by_choice();
        let placed = Placed::all(&self.nodes);
        let mut settled = Vec::new();

        for (index, Placed { node, .. }) in placed.iter().enumerate() {
            let Some(mut condition) = node.attributes.condition.clone() else {
                continue;
            };
            let scope = Scope::at(&placed, index);
            let holes = condition.holes(&scope);

            if condition.forget_set_options(&sets, gone) {
                let is_incomplete = condition.holes(&scope) > holes;

                settled.push((node.id.clone(), condition, is_incomplete));
            }
        }

        let mut incomplete = Vec::new();

        for (id, condition, is_incomplete) in settled {
            if let Ok(node) = node_mut(&mut self.nodes, &id) {
                node.attributes.condition = Some(condition);
                node.edits = node.edits.wrapping_add(1);
            }

            if is_incomplete {
                incomplete.push(id);
            }
        }

        incomplete
    }

    /// Has the condition, which routes applications, follow the form from the schema it was
    /// `before` to this one: it counts its numbers in the units their sources now have, and loses
    /// the options these no longer list. Whatever else the schema refuses of it stays as it is,
    /// for whoever corrects it to find what it was.
    pub fn settle_route(&self, route: &mut Condition, before: &Schema) {
        let scope = self.routing_scope();

        route.each_rule(&mut |rule| rule.forget_unknown_options(&scope));
        route.recount(&scope, &before.units());
    }

    /// The options of option sets the condition names, which routes applications: see
    /// `set_options_named`.
    pub fn set_options_routed_by(&self, route: &Condition) -> HashSet<SetOption> {
        let mut named = HashSet::new();
        route.name_set_options(&self.sets_by_choice(), &mut named);

        named
    }

    /// Takes from the condition, which routes applications, those of the options that it names,
    /// which their option sets don't have.
    pub fn forget_set_options_of(&self, route: &mut Condition, gone: &HashSet<SetOption>) {
        route.forget_set_options(&self.sets_by_choice(), gone);
    }

    /// The option set of each choice that leaves its options to one, at the version it goes by.
    pub fn sets_by_choice(&self) -> HashMap<NodeId, SetVersion> {
        Placed::all(&self.nodes)
            .into_iter()
            .filter_map(|placed| Some((placed.node.id.clone(), placed.node.attributes.kind.option_set()?)))
            .collect()
    }
}

impl Condition {
    /// How many things the condition lacks, whatever else is wrong with it.
    fn holes(&self, scope: &Scope<'_>) -> usize {
        let issues = self.check(scope).err().unwrap_or_default();

        issues.iter().filter(|issue| issue.issue.is_hole()).count()
    }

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

    fn each_rule(&mut self, change: &mut impl FnMut(&mut Rule)) {
        match self {
            Condition::All(operands) | Condition::Any(operands) => {
                for operand in operands {
                    operand.each_rule(change);
                }
            }
            Condition::Rule(rule) => change(rule),
        }
    }

    /// Counts the numbers of its rules in the units their sources have, given those they had, and
    /// tells whether there was any to count.
    pub(in crate::models::schema) fn recount(&mut self, scope: &Scope<'_>, units: &HashMap<&NodeId, Unit>) -> bool {
        match self {
            Condition::All(operands) | Condition::Any(operands) => {
                let recounted: Vec<bool> = operands
                    .iter_mut()
                    .map(|operand| operand.recount(scope, units))
                    .collect();

                recounted.contains(&true)
            }
            Condition::Rule(rule) => rule.recount(scope, units),
        }
    }

    pub(in crate::models::schema) fn name_set_options(
        &self,
        sets: &HashMap<NodeId, SetVersion>,
        named: &mut HashSet<SetOption>,
    ) {
        match self {
            Condition::All(operands) | Condition::Any(operands) => {
                for operand in operands {
                    operand.name_set_options(sets, named);
                }
            }
            Condition::Rule(rule) => {
                if let Some(set) = rule.set(sets) {
                    named.extend(rule.options().map(|id| (set, OptionId::from(id.to_owned()))));
                }
            }
        }
    }

    /// Tells whether there was anything to take.
    fn forget_set_options(&mut self, sets: &HashMap<NodeId, SetVersion>, gone: &HashSet<SetOption>) -> bool {
        match self {
            Condition::All(operands) | Condition::Any(operands) => {
                let forgot: Vec<bool> = operands
                    .iter_mut()
                    .map(|operand| operand.forget_set_options(sets, gone))
                    .collect();

                forgot.contains(&true)
            }
            Condition::Rule(rule) => {
                let Some(set) = rule.set(sets) else {
                    return false;
                };
                let named = rule.values.len();

                rule.values.retain(
                    |value| !matches!(value, Constant::Text(id) if gone.contains(&(set, OptionId::from(id.clone())))),
                );

                rule.values.len() < named
            }
        }
    }

    /// Checks that the condition is written as one that is read back: what is stored has to be.
    pub(in crate::models) fn read_back(&self) -> Result<(), ParseError> {
        let written = serde_json::to_value(self).unwrap_or(Json::Null);

        Condition::parse(&written).map(|_| ())
    }
}

impl Rule {
    /// The option set of the choice the rule looks at, when it leaves its options to one.
    fn set(&self, sets: &HashMap<NodeId, SetVersion>) -> Option<SetVersion> {
        let Column::Node(source) = self.source.as_ref()?;

        sets.get(source).copied()
    }

    /// What its values name, when they name options.
    fn options(&self) -> impl Iterator<Item = &str> {
        self.values.iter().filter_map(|value| match value {
            Constant::Text(id) => Some(id.as_str()),
            _ => None,
        })
    }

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
                RuleIssue::UnknownOption { option } => self.forget_option(&option),
                RuleIssue::NoSource | RuleIssue::NoOperator | RuleIssue::NoValue => break,
            }

            repaired = true;
        }

        repaired
    }

    fn forget_unknown_options(&mut self, scope: &Scope<'_>) {
        while let Some(RuleIssue::UnknownOption { option }) = self.refused(scope) {
            self.forget_option(&option);
        }
    }

    fn forget_option(&mut self, option: &str) {
        self.values
            .retain(|value| !matches!(value, Constant::Text(id) if id == option));
    }

    /// Counts the number its source is compared to in the unit the source has, given the one it
    /// had, as long as one converts to the other: the number stands as it is otherwise, as the
    /// bounds of the source do. What the new unit can't count exactly goes to the next number it
    /// can on the side that takes the same answers: a whole number of metres is at least 1.5 when
    /// it is at least 2. No answer is equal to one it can't count, which is left to complete, as is
    /// one that gets too large.
    fn recount(&mut self, scope: &Scope<'_>, units: &HashMap<&NodeId, Unit>) -> bool {
        let Some(source) = self.source.as_ref().and_then(|column| scope.source(column)) else {
            return false;
        };
        let (Some(&from), Some(to)) = (units.get(&source.id), source.attributes.kind.unit()) else {
            return false;
        };
        let Some(comparison) = self.operator.and_then(|operator| operator.comparison()) else {
            return false;
        };

        if from == to || !from.converts_to(to) || self.values.is_empty() {
            return false;
        }

        let decimals = match source.attributes.kind {
            NodeKind::Float { .. } => Schema::MAX_DECIMALS,
            _ => 0,
        };

        self.values = self
            .values
            .iter()
            .filter_map(|value| {
                let Constant::Number(number) = value else {
                    return None;
                };
                let (below, above) = from.count_in(*number, to, decimals)?;

                match comparison {
                    Comparison::Lt | Comparison::GtEq => Some(above),
                    Comparison::LtEq | Comparison::Gt => Some(below),
                    Comparison::Eq | Comparison::NotEq => (below == above).then_some(below),
                }
            })
            .filter(|number| is_countable(*number))
            .map(Constant::Number)
            .collect();

        true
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
