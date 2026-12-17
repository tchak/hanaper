use std::cell::Cell;
use std::collections::HashMap;
use std::iter;

use laravel::time::civil;
use serde::Serialize;

use super::check::Scope;
use super::eval::{Predicate, Resolved, Test};
use super::{Column, Possible};
use crate::models::schema::{Node, NodeId, Placed, Schema};

/// A condition that no answers get to hold where it has to, and what keeps it from holding:
/// that of a node, which is then never shown, or one of those an `or` of it holds as long as
/// one of does, which the node is then never shown for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct NeverHolds {
    pub node: NodeId,
    /// The place of the condition in that of the node, for one of those an `or` holds. Empty
    /// for the condition of the node as a whole.
    pub place: Vec<usize>,
    pub contradictions: Vec<Contradiction>,
}

/// A field that rules leave nothing to be, which keeps them from holding together:
/// `[">=", "node:jqbms", 18]` and `["<", "node:jqbms", 10]`. The rules are those of the
/// condition of a node, and those of the conditions of all that has to be shown for it to be.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Contradiction {
    pub column: Column,
    /// The place of each of the rules on it in the condition of the node, as a `ConditionIssue`
    /// tells that of a rule.
    pub rules: Vec<Vec<usize>>,
    /// The rules on it in the conditions of other nodes.
    pub others: Vec<OtherRule>,
    /// Whether the rules would hold together were it not for the limits of the field: they
    /// are then at odds with its bounds, or with its having to be positive or in the past,
    /// rather than with each other.
    pub limited: bool,
}

/// A rule of another node than the one that is looked at, which has to hold for that one to be
/// shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OtherRule {
    /// The node whose condition it is a rule of: a page, a section or a repetition that holds the
    /// node that is looked at, a field that one of its rules needs an answer to, or what one of
    /// these needs to be shown in turn.
    pub node: NodeId,
    /// Its place in that condition.
    pub place: Vec<usize>,
    /// The place, in the condition of the node that is looked at, of the rule this one has to
    /// hold for. None when it has to hold for what holds that node to be shown.
    pub needed_by: Option<Vec<usize>>,
}

/// What the search goes by of a node.
struct Known<'a> {
    node: &'a Node,
    parent: Option<&'a NodeId>,
    /// None for a node without one, and for one whose condition counts as one that holds.
    condition: Option<&'a Resolved>,
    /// The places of the conditions its `or`s are read without.
    closed: Vec<Vec<usize>>,
}

/// A part of the condition of a node, and where it is.
#[derive(Clone)]
struct Part<'a> {
    of: &'a Known<'a>,
    /// Its place among the conditions of each `and` or `or` that leads to it.
    place: Vec<usize>,
    /// See `OtherRule`.
    needed_by: Option<Vec<usize>>,
    condition: &'a Resolved,
}

/// A rule that has to hold, and where it is, as a `Part` is.
#[derive(Clone)]
struct Asked<'a> {
    node: &'a NodeId,
    place: Vec<usize>,
    needed_by: Option<Vec<usize>>,
    test: &'a Test,
}

/// What has to hold on one way through the `or`s.
#[derive(Clone, Default)]
struct Held<'a> {
    asked: Vec<Asked<'a>>,
    /// The nodes that have to be shown. Each brings its condition once, however many rules
    /// need it.
    shown: Vec<&'a NodeId>,
}

/// Looks for a way a node can be shown: for its condition to hold along with that of all that
/// has to be shown for it to be. Together they are as many ways to hold as their `or`s have
/// branches, multiplied: they are never listed. The `and`s are opened into rules that all have
/// to hold, which are looked at for a field they leave nothing to be: see `Possible`. As long
/// as there is none, an `or` is opened and one of its branches tried with the rules so far, and
/// the next one once that one comes to nothing. Rules that are at odds end every way to hold
/// that has them at once, before the `or`s left to open multiply it.
struct Search<'a> {
    nodes: &'a HashMap<&'a NodeId, Known<'a>>,
    /// The node that is looked at, which is not yet one of the nodes.
    target: &'a Known<'a>,
    now: civil::DateTime,
    /// How many times the rules were looked at for the node, over all the searches it takes.
    steps: &'a Cell<usize>,
}

impl Schema {
    /// The conditions that never hold, in the order of the schema, at the moment `now`.
    ///
    /// A node is shown when its condition holds and what holds it is shown. Only `blank?`
    /// holds of a field that isn't shown, so any other rule needs its source to be shown as
    /// well, with all that takes in turn. A node that can be shown is then looked at for each
    /// of the conditions an `or` of it holds: one that never holds while the node is shown is
    /// there for nothing.
    ///
    /// What is wrong is told once, where it is. The condition of a node that is never shown
    /// counts as one that holds to the nodes that depend on it, as does one that is still to
    /// complete, and an `or` is read by them without what never holds of it.
    pub fn never_holding(&self, now: civil::DateTime) -> Vec<NeverHolds> {
        let placed = Placed::all(&self.nodes);
        let resolved = |(index, Placed { node, .. }): (usize, &Placed<'_>)| {
            let condition = node.attributes.condition.as_ref()?;

            condition.check(&Scope::at(&placed, index)).ok()
        };
        let conditions: Vec<Option<Resolved>> = placed.iter().enumerate().map(resolved).collect();
        let mut nodes = HashMap::new();
        let mut found = Vec::new();

        for (&Placed { node, parent, .. }, condition) in placed.iter().zip(&conditions) {
            let steps = Cell::new(0);
            let contradictions = |target: &Known<'_>| {
                let search = Search {
                    nodes: &nodes,
                    target,
                    now,
                    steps: &steps,
                };

                search.contradictions()
            };
            let mut never_holds = |place: Vec<usize>, contradictions: Vec<Contradiction>| {
                found.push(NeverHolds {
                    node: node.id.clone(),
                    place,
                    contradictions,
                })
            };
            let mut known = Known {
                node,
                parent,
                condition: condition.as_ref(),
                closed: Vec::new(),
            };

            let against_it = contradictions(&known);

            if !against_it.is_empty() {
                known.condition = None;
                never_holds(Vec::new(), against_it);
            }

            let alternatives = known.condition.map(Resolved::alternatives).unwrap_or_default();

            for (place, others) in alternatives {
                let against_it = contradictions(&Known {
                    closed: others,
                    ..known
                });

                if !against_it.is_empty() {
                    known.closed.push(place.clone());
                    never_holds(place, against_it);
                }
            }

            nodes.insert(&node.id, known);
        }

        found
    }
}

impl Resolved {
    fn looks_at(&self, column: &Column) -> bool {
        match self {
            Resolved::All(operands) | Resolved::Any(operands) => {
                operands.iter().any(|operand| operand.looks_at(column))
            }
            Resolved::Test(test) => test.column == *column,
        }
    }

    /// The place of each of the conditions an `or` of it holds as long as one of does, with
    /// the places of those that could hold in its stead: the others of the `or`, and of each
    /// `or` that leads to it. Read without them, the condition only holds when that one does.
    fn alternatives(&self) -> Vec<(Vec<usize>, Vec<Vec<usize>>)> {
        let mut found = Vec::new();
        self.collect_alternatives(&[], &mut Vec::new(), &mut found);

        found
    }

    fn collect_alternatives(
        &self,
        place: &[usize],
        others: &mut Vec<Vec<usize>>,
        found: &mut Vec<(Vec<usize>, Vec<Vec<usize>>)>,
    ) {
        let (Resolved::All(operands) | Resolved::Any(operands)) = self else {
            return;
        };
        let at = |index: usize| [place, &[index]].concat();

        for (index, operand) in operands.iter().enumerate() {
            let before = others.len();

            if matches!(self, Resolved::Any(_)) {
                others.extend((0..operands.len()).filter(|other| *other != index).map(at));
                found.push((at(index), others.clone()));
            }

            operand.collect_alternatives(&at(index), others, found);
            others.truncate(before);
        }
    }
}

impl<'a> Search<'a> {
    /// How many times the rules are looked at for a node before its searches give up. What
    /// they gave up on is taken to hold: nothing is refused for want of an answer.
    const MAX_STEPS: usize = 10_000;

    /// What keeps the node from ever being shown: none when it can be. A node is as good as
    /// shown while one of the ways it has to be has no field asked for what it can't be, so
    /// every way it has is told with the fields that end it.
    fn contradictions(self) -> Vec<Contradiction> {
        // Without a condition, a node is shown whenever what holds it is, which is looked at
        // there.
        if self.target.condition.is_none() {
            return Vec::new();
        }

        let mut held = Held::default();
        let mut choices = Vec::new();

        self.bring(self.target, None, &mut held, &mut choices);

        self.run(choices, held).err().unwrap_or_default()
    }

    /// Whether the parts can all hold along with what is held already, or else the fields that
    /// keep them from it, whichever way they are read.
    fn run(&self, parts: Vec<Part<'a>>, mut held: Held<'a>) -> Result<(), Vec<Contradiction>> {
        self.steps.set(self.steps.get() + 1);

        if self.steps.get() > Self::MAX_STEPS {
            return Ok(());
        }

        let mut choices = Vec::new();

        for part in parts {
            self.open(part, &mut held, &mut choices);
        }

        let found = self.at_odds(&held.asked);

        if !found.is_empty() {
            return Err(found);
        }

        if choices.is_empty() {
            return Ok(());
        }

        // The `or` opened first is one on a field the rules narrow already, where a branch
        // that can't hold shows before the others are tried with it.
        let is_narrowed = |choice: &Part<'_>| {
            let mut asked = held.asked.iter();

            asked.any(|asked| choice.condition.looks_at(&asked.test.column))
        };
        let choice = choices.remove(choices.iter().position(is_narrowed).unwrap_or(0));
        let mut all = Vec::new();

        for branch in choice.operands() {
            let parts = iter::once(branch).chain(choices.iter().cloned()).collect();

            let Err(found) = self.run(parts, held.clone()) else {
                return Ok(());
            };

            for contradiction in found {
                if !all.contains(&contradiction) {
                    all.push(contradiction);
                }
            }
        }

        Err(all)
    }

    /// Sorts what a part comes to once its `and`s are opened: the rules that all have to hold,
    /// with what their sources take to be shown, and the `or`s, each of which has a branch to
    /// choose.
    fn open(&self, part: Part<'a>, held: &mut Held<'a>, choices: &mut Vec<Part<'a>>) {
        match part.condition {
            Resolved::All(_) => {
                for operand in part.operands() {
                    self.open(operand, held, choices);
                }
            }
            Resolved::Any(_) => choices.push(part),
            Resolved::Test(test) => {
                let Column::Node(source) = &test.column;
                let needs_answer = test.predicate != Predicate::Blank;
                let needed_by = match part.of.node.id == self.target.node.id {
                    true => Some(part.place.clone()),
                    false => part.needed_by.clone(),
                };

                held.asked.push(Asked {
                    node: &part.of.node.id,
                    place: part.place,
                    needed_by: part.needed_by,
                    test,
                });

                if needs_answer {
                    self.show(source, needed_by, held, choices);
                }
            }
        }
    }

    /// Has the node be shown along with the rest, unless it has to be already.
    fn show(&self, id: &'a NodeId, needed_by: Option<Vec<usize>>, held: &mut Held<'a>, choices: &mut Vec<Part<'a>>) {
        if let Some(known) = self.nodes.get(id).filter(|_| !held.shown.contains(&id)) {
            self.bring(known, needed_by, held, choices);
        }
    }

    /// Brings what it takes for the node to be shown: for its condition to hold, and for what
    /// holds it to be shown.
    fn bring(
        &self,
        known: &'a Known<'a>,
        needed_by: Option<Vec<usize>>,
        held: &mut Held<'a>,
        choices: &mut Vec<Part<'a>>,
    ) {
        held.shown.push(&known.node.id);

        if let Some(condition) = known.condition {
            let part = Part {
                of: known,
                place: Vec::new(),
                needed_by: needed_by.clone(),
                condition,
            };

            self.open(part, held, choices);
        }

        if let Some(parent) = known.parent {
            self.show(parent, needed_by, held, choices);
        }
    }

    /// The fields that the rules leave nothing to be, in the order they are first looked at.
    /// A rule asks of one field, so each is told on its own what the rules on it leave.
    fn at_odds(&self, asked: &[Asked<'a>]) -> Vec<Contradiction> {
        let mut columns: Vec<&Column> = Vec::new();

        for Asked { test, .. } in asked {
            if !columns.contains(&&test.column) {
                columns.push(&test.column);
            }
        }

        columns
            .into_iter()
            .filter_map(|column| {
                let Column::Node(id) = column;
                let kind = &self.nodes.get(id)?.node.attributes.kind;
                let on_it = || asked.iter().filter(|asked| asked.test.column == *column);
                let left = |possible: Possible| {
                    on_it().fold(possible, |possible, asked| possible.narrow(&asked.test.predicate))
                };

                if !left(Possible::of(kind, self.now)?).is_empty() {
                    return None;
                }

                let (own, others): (Vec<_>, Vec<_>) = on_it().partition(|asked| *asked.node == self.target.node.id);

                Some(Contradiction {
                    column: column.clone(),
                    rules: own.into_iter().map(|asked| asked.place.clone()).collect(),
                    others: others.into_iter().map(Asked::elsewhere).collect(),
                    limited: !left(Possible::unlimited(kind)?).is_empty(),
                })
            })
            .collect()
    }
}

impl<'a> Part<'a> {
    /// The conditions of an `and` or an `or`, each at its place, short of those the `or`s of
    /// the node are read without.
    fn operands(&self) -> Vec<Part<'a>> {
        let (Resolved::All(operands) | Resolved::Any(operands)) = self.condition else {
            return Vec::new();
        };

        let placed = (0..).zip(operands).map(|(index, condition)| Part {
            of: self.of,
            place: [self.place.as_slice(), &[index]].concat(),
            needed_by: self.needed_by.clone(),
            condition,
        });

        placed.filter(|part| !self.of.closed.contains(&part.place)).collect()
    }
}

impl Asked<'_> {
    /// The rule as one of another node than the one that is looked at.
    fn elsewhere(&self) -> OtherRule {
        OtherRule {
            node: self.node.clone(),
            place: self.place.clone(),
            needed_by: self.needed_by.clone(),
        }
    }
}
