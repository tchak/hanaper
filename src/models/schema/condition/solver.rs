use std::cell::Cell;
use std::collections::{HashMap, HashSet};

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

/// What `NeverHolds` tells of the condition of a node, for one that may be no node's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Unmet {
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
    /// The node whose condition it is a rule of: a page, a section, a repetition or a field set
    /// that holds the node that is looked at, a field that one of its rules needs an answer to, or what one of
    /// these needs to be shown in turn.
    pub node: NodeId,
    /// Its place in that condition.
    pub place: Vec<usize>,
    /// The place, in the condition of the node that is looked at, of the rule this one has to
    /// hold for. None when it has to hold for what holds that node to be shown.
    pub needed_by: Option<Vec<usize>>,
}

/// What the search goes by of a node, or of a condition that is no node's.
struct Known<'a> {
    /// None for a condition that is no node's, such as one that routes applications to a team.
    node: Option<&'a Node>,
    parent: Option<&'a NodeId>,
    /// None for a node without one, and for one whose condition counts as one that holds.
    condition: Option<&'a Resolved>,
    /// The places of the conditions its `or`s are read without.
    closed: Vec<Vec<usize>>,
}

/// A part of the condition of a node, and where it is.
struct Part<'a> {
    of: &'a Known<'a>,
    /// Its place among the conditions of each `and` or `or` that leads to it.
    place: Vec<usize>,
    /// See `OtherRule`.
    needed_by: Option<Vec<usize>>,
    condition: &'a Resolved,
}

/// A rule that has to hold, and where it is, as a `Part` is.
struct Asked<'a> {
    node: Option<&'a NodeId>,
    place: Vec<usize>,
    needed_by: Option<Vec<usize>>,
    test: &'a Test,
}

/// What has to hold on the way through the `or`s that is being tried. What a branch brings is
/// taken back once it comes to nothing, rather than each branch having a copy of its own: see
/// `Mark`.
#[derive(Default)]
struct Held<'a> {
    asked: Vec<Asked<'a>>,
    /// The places in `asked` of the rules on each field.
    by_column: HashMap<&'a Column, Vec<usize>>,
    /// The nodes that have to be shown. Each brings its condition once, however many rules
    /// need it.
    shown: Vec<&'a NodeId>,
    is_shown: HashSet<&'a NodeId>,
    /// The `or`s left to open, the next one last.
    choices: Vec<Part<'a>>,
}

/// How much was held before a branch was opened.
#[derive(Clone, Copy)]
struct Mark {
    asked: usize,
    shown: usize,
    choices: usize,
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
    /// How much was looked at for the node, over all the searches it takes: see `MAX_LOOKS`.
    looks: &'a Cell<usize>,
}

/// The nodes of a schema along with what their conditions ask, to look for what holds with them.
pub(in crate::models::schema) struct Solver<'a> {
    nodes: HashMap<&'a NodeId, Known<'a>>,
    never_holding: Vec<NeverHolds>,
    now: civil::DateTime,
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
        let conditions = Solver::conditions(&placed);

        Solver::new(&placed, &conditions, now).never_holding
    }
}

impl<'a> Solver<'a> {
    /// The condition of each node, for those that can be resolved.
    pub(in crate::models::schema) fn conditions(placed: &[Placed<'_>]) -> Vec<Option<Resolved>> {
        let resolved = |(index, Placed { node, .. }): (usize, &Placed<'_>)| {
            let condition = node.attributes.condition.as_ref()?;

            condition.check(&Scope::at(placed, index)).ok()
        };

        placed.iter().enumerate().map(resolved).collect()
    }

    /// Goes through the nodes, given the condition of each, in the order of their schema.
    pub(in crate::models::schema) fn new(
        placed: &[Placed<'a>],
        conditions: &'a [Option<Resolved>],
        now: civil::DateTime,
    ) -> Self {
        let mut solver = Solver {
            nodes: HashMap::new(),
            never_holding: Vec::new(),
            now,
        };

        for (&Placed { node, parent, .. }, condition) in placed.iter().zip(conditions) {
            let mut known = Known {
                node: Some(node),
                parent,
                condition: condition.as_ref(),
                closed: Vec::new(),
            };
            let unmet = solver.settle(&mut known);

            solver
                .never_holding
                .extend(unmet.into_iter().map(|Unmet { place, contradictions }| NeverHolds {
                    node: node.id.clone(),
                    place,
                    contradictions,
                }));
            solver.nodes.insert(&node.id, known);
        }

        solver
    }

    /// What never holds of a condition that is no node's, but looks at the fields of the schema:
    /// the whole of it, or some of the conditions an `or` of it holds.
    pub(in crate::models::schema) fn unmet(&self, condition: &Resolved) -> Vec<Unmet> {
        self.settle(&mut Known {
            node: None,
            parent: None,
            condition: Some(condition),
            closed: Vec::new(),
        })
    }

    /// Whether some answers may get a condition that is no node's to hold, and how much it took to
    /// tell: see `Search::MAX_LOOKS`.
    pub(in crate::models::schema) fn can_hold(&self, condition: &Resolved) -> (bool, usize) {
        let target = Known {
            node: None,
            parent: None,
            condition: Some(condition),
            closed: Vec::new(),
        };

        let looks = Cell::new(0);
        let can_hold = self.contradictions(&target, &looks).is_empty();

        (can_hold, looks.get())
    }

    /// Tells what never holds of what is known, which is then read without it.
    fn settle(&self, known: &mut Known<'_>) -> Vec<Unmet> {
        let looks = Cell::new(0);
        let against_it = self.contradictions(known, &looks);

        if !against_it.is_empty() {
            known.condition = None;

            return vec![Unmet {
                place: Vec::new(),
                contradictions: against_it,
            }];
        }

        let mut unmet = Vec::new();
        let alternatives = known.condition.map(Resolved::alternatives).unwrap_or_default();

        for (place, others) in alternatives {
            let alone = Known {
                closed: others,
                ..*known
            };
            let against_it = self.contradictions(&alone, &looks);

            if !against_it.is_empty() {
                known.closed.push(place.clone());
                unmet.push(Unmet {
                    place,
                    contradictions: against_it,
                });
            }
        }

        unmet
    }

    fn contradictions(&self, target: &Known<'_>, looks: &Cell<usize>) -> Vec<Contradiction> {
        let search = Search {
            nodes: &self.nodes,
            target,
            now: self.now,
            looks,
        };

        search.contradictions()
    }
}

impl<'a> Known<'a> {
    fn id(&self) -> Option<&'a NodeId> {
        self.node.map(|node| &node.id)
    }
}

impl Resolved {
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

impl<'a> Held<'a> {
    fn ask(&mut self, asked: Asked<'a>) {
        let rules = self.by_column.entry(&asked.test.column).or_default();

        rules.push(self.asked.len());
        self.asked.push(asked);
    }

    /// Has the node be shown, and tells whether it didn't have to be already.
    fn show(&mut self, id: &'a NodeId) -> bool {
        let is_new = self.is_shown.insert(id);

        if is_new {
            self.shown.push(id);
        }

        is_new
    }

    fn mark(&self) -> Mark {
        Mark {
            asked: self.asked.len(),
            shown: self.shown.len(),
            choices: self.choices.len(),
        }
    }

    fn take_back(&mut self, to: Mark) {
        for asked in self.asked.drain(to.asked..) {
            if let Some(rules) = self.by_column.get_mut(&asked.test.column) {
                rules.pop();
            }
        }

        for id in self.shown.drain(to.shown..) {
            self.is_shown.remove(id);
        }

        self.choices.truncate(to.choices);
    }

    /// The fields that something was asked of since the mark, in the order they were first asked
    /// anything.
    fn columns_since(&self, mark: Mark) -> Vec<&'a Column> {
        let asked = self.asked[mark.asked..].iter();
        let mut columns: Vec<&Column> = asked.map(|asked| &asked.test.column).collect();

        columns.sort_by_cached_key(|column| self.by_column[*column][0]);
        columns.dedup();

        columns
    }
}

impl<'a> Search<'a> {
    /// How much is looked at for a node before its searches give up: the conditions that are
    /// opened and gone through, and the values and the options of the rules and the fields that
    /// are held against each other. What they gave up on is taken to hold: nothing is refused for
    /// want of an answer. It counts what takes time, so that no form takes long, however its
    /// nodes depend on each other.
    const MAX_LOOKS: usize = 10_000;

    /// How many contradictions are told of a condition: there may be as many as there are ways to
    /// read its `or`s, which multiply.
    const MAX_TOLD: usize = 20;

    /// What keeps the node from ever being shown: none when it can be. A node is as good as
    /// shown while one of the ways it has to be has no field asked for what it can't be, so
    /// every way it has is told with the fields that end it, up to `MAX_TOLD`.
    fn contradictions(self) -> Vec<Contradiction> {
        // Without a condition, a node is shown whenever what holds it is, which is looked at
        // there.
        if self.target.condition.is_none() || self.has_given_up() {
            return Vec::new();
        }

        let mut held = Held::default();
        let start = held.mark();

        self.bring(self.target, None, &mut held);

        self.run(&mut held, start).err().unwrap_or_default()
    }

    fn look(&self, times: usize) {
        self.looks.set(self.looks.get().saturating_add(times));
    }

    fn has_given_up(&self) -> bool {
        self.looks.get() > Self::MAX_LOOKS
    }

    /// Whether what is held can all hold, or else the fields that keep it from it, whichever way
    /// its `or`s are read. What was held at the mark was found to hold, short of those.
    fn run(&self, held: &mut Held<'a>, since: Mark) -> Result<(), Vec<Contradiction>> {
        // They are opened from the last one, so that those a branch brings come in their order
        // and ahead of the others.
        held.choices[since.choices..].reverse();

        let found = self.at_odds(held, since);

        if !found.is_empty() {
            return Err(found);
        }

        // The `or` opened first is one on a field the rules narrow already, where a branch
        // that can't hold shows before the others are tried with it.
        let narrowed = held
            .choices
            .iter()
            .rposition(|choice| self.is_narrowed(choice.condition, held));
        let Some(next) = narrowed.or(held.choices.len().checked_sub(1)) else {
            return Ok(());
        };

        let choice = held.choices.remove(next);
        let mut all = Vec::new();

        for branch in choice.operands() {
            if self.has_given_up() {
                return Ok(());
            }

            let before = held.mark();
            self.open(branch, held);

            let Err(found) = self.run(held, before) else {
                return Ok(());
            };

            held.take_back(before);

            for contradiction in found {
                if all.len() < Self::MAX_TOLD && !all.contains(&contradiction) {
                    all.push(contradiction);
                }
            }
        }

        held.choices.insert(next, choice);

        Err(all)
    }

    /// Whether one of the rules of the condition is on a field that something is asked of already.
    fn is_narrowed(&self, condition: &Resolved, held: &Held<'a>) -> bool {
        match condition {
            Resolved::All(operands) | Resolved::Any(operands) => {
                operands.iter().any(|operand| self.is_narrowed(operand, held))
            }
            Resolved::Test(test) => {
                self.look(1);

                held.by_column.get(&test.column).is_some_and(|rules| !rules.is_empty())
            }
        }
    }

    /// Sorts what a part comes to once its `and`s are opened: the rules that all have to hold,
    /// with what their sources take to be shown, and the `or`s, each of which has a branch to
    /// choose. Nothing more is opened once the search gives up: the rules that are at odds by
    /// then would be whatever else is asked.
    fn open(&self, part: Part<'a>, held: &mut Held<'a>) {
        if self.has_given_up() {
            return;
        }

        self.look(1);

        match part.condition {
            Resolved::All(_) => {
                for operand in part.operands() {
                    self.open(operand, held);
                }
            }
            Resolved::Any(_) => held.choices.push(part),
            Resolved::Test(test) => {
                let Column::Node(source) = &test.column;
                let needs_answer = test.predicate != Predicate::Blank;
                let needed_by = match part.of.id() == self.target.id() {
                    true => Some(part.place.clone()),
                    false => part.needed_by.clone(),
                };

                held.ask(Asked {
                    node: part.of.id(),
                    place: part.place,
                    needed_by: part.needed_by,
                    test,
                });

                if needs_answer {
                    self.show(source, needed_by, held);
                }
            }
        }
    }

    /// Has the node be shown along with the rest, unless it has to be already.
    fn show(&self, id: &'a NodeId, needed_by: Option<Vec<usize>>, held: &mut Held<'a>) {
        if let Some(known) = self.nodes.get(id) {
            self.bring(known, needed_by, held);
        }
    }

    /// Brings what it takes for the node to be shown, unless it was already: for its condition to
    /// hold, and for what holds it to be shown.
    fn bring(&self, known: &'a Known<'a>, needed_by: Option<Vec<usize>>, held: &mut Held<'a>) {
        if known.id().is_some_and(|id| !held.show(id)) {
            return;
        }

        if let Some(condition) = known.condition {
            let part = Part {
                of: known,
                place: Vec::new(),
                needed_by: needed_by.clone(),
                condition,
            };

            self.open(part, held);
        }

        if let Some(parent) = known.parent {
            self.show(parent, needed_by, held);
        }
    }

    /// The fields that the rules leave nothing to be, in the order they are first looked at.
    /// A rule asks of one field, so each is told on its own what the rules on it leave, and only
    /// those that something was asked of since the mark can have nothing left to be.
    fn at_odds(&self, held: &Held<'a>, since: Mark) -> Vec<Contradiction> {
        held.columns_since(since)
            .into_iter()
            .filter_map(|column| {
                let Column::Node(id) = column;
                let kind = &self.nodes.get(id)?.node?.attributes.kind;
                let on_it = || held.by_column[column].iter().map(|place| &held.asked[*place]);
                let left = |possible: Possible| {
                    on_it().fold(possible, |possible, asked| possible.narrow(&asked.test.predicate))
                };

                self.look(kind.inline_options().map_or(1, <[_]>::len));
                self.look(on_it().map(|asked| asked.test.predicate.size()).sum());

                if !left(Possible::of(kind, self.now)?).is_empty() {
                    return None;
                }

                let (own, others): (Vec<_>, Vec<_>) = on_it().partition(|asked| asked.node == self.target.id());

                Some(Contradiction {
                    column: column.clone(),
                    rules: own.into_iter().map(|asked| asked.place.clone()).collect(),
                    others: others.into_iter().filter_map(Asked::elsewhere).collect(),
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
    fn elsewhere(&self) -> Option<OtherRule> {
        Some(OtherRule {
            node: self.node?.clone(),
            place: self.place.clone(),
            needed_by: self.needed_by.clone(),
        })
    }
}
