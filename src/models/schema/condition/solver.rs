use std::iter;

use laravel::time::civil;

use super::check::Scope;
use super::eval::{Resolved, Test};
use super::{Column, Possible};

/// A field that rules of a condition leave nothing to be, which keeps them from holding
/// together: `[">=", "node:jqbms", 18]` and `["<", "node:jqbms", 10]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contradiction {
    pub column: Column,
    /// The place of each of the rules on it, as a `ConditionIssue` tells that of a rule.
    pub rules: Vec<Vec<usize>>,
    /// Whether the rules would hold together were it not for the limits of the field: they
    /// are then at odds with its bounds, or with its having to be positive or in the past,
    /// rather than with each other.
    pub limited: bool,
}

/// A part of a condition, and its place among the conditions of each `and` or `or` that leads
/// to it.
#[derive(Clone)]
struct Part<'a> {
    place: Vec<usize>,
    condition: &'a Resolved,
}

/// A rule that has to hold, and its place in the condition.
#[derive(Clone)]
struct Asked<'a> {
    place: Vec<usize>,
    test: &'a Test,
}

/// Looks for a way a condition can hold. A condition is as many ways to hold as its `or`s
/// have branches, multiplied: they are never listed. Its `and`s are opened into rules that all
/// have to hold, which are looked at for a field they leave nothing to be: see `Possible`. As
/// long as there is none, an `or` is opened and one of its branches tried with the rules so
/// far, and the next one once that one comes to nothing. Rules that are at odds end every way
/// to hold that has them at once, before the `or`s left to open multiply it.
struct Search<'a> {
    scope: &'a Scope<'a>,
    now: civil::DateTime,
    steps: usize,
}

impl Resolved {
    /// What keeps the condition from ever holding, on a node that may refer to the scope and at
    /// the moment `now`: none when it can hold. A condition is as good as none while one of
    /// its ways to hold has no field asked for what it can't be, so every way it has is told
    /// with the fields that end it.
    pub fn contradictions(&self, scope: &Scope<'_>, now: civil::DateTime) -> Vec<Contradiction> {
        let mut search = Search { scope, now, steps: 0 };
        let whole = Part {
            place: Vec::new(),
            condition: self,
        };

        search.run(vec![whole], Vec::new()).err().unwrap_or_default()
    }

    fn looks_at(&self, column: &Column) -> bool {
        match self {
            Resolved::All(operands) | Resolved::Any(operands) => {
                operands.iter().any(|operand| operand.looks_at(column))
            }
            Resolved::Test(test) => test.column == *column,
        }
    }
}

impl<'a> Search<'a> {
    /// How many times a search looks at the rules it has before it gives up. A condition it
    /// gave up on is taken to hold: nothing is refused for want of an answer.
    const MAX_STEPS: usize = 10_000;

    /// Whether the parts can all hold along with the rules that are asked already, or else the
    /// fields that keep them from it, whichever way they are read.
    fn run(&mut self, parts: Vec<Part<'a>>, mut asked: Vec<Asked<'a>>) -> Result<(), Vec<Contradiction>> {
        self.steps += 1;

        if self.steps > Self::MAX_STEPS {
            return Ok(());
        }

        let mut choices = Vec::new();

        for part in parts {
            part.open(&mut asked, &mut choices);
        }

        let found = self.at_odds(&asked);

        if !found.is_empty() {
            return Err(found);
        }

        if choices.is_empty() {
            return Ok(());
        }

        // The `or` opened first is one on a field the rules narrow already, where a branch
        // that can't hold shows before the others are tried with it.
        let is_narrowed = |choice: &Part<'_>| asked.iter().any(|asked| choice.condition.looks_at(&asked.test.column));
        let choice = choices.remove(choices.iter().position(is_narrowed).unwrap_or(0));
        let mut all = Vec::new();

        for branch in choice.operands() {
            let parts = iter::once(branch).chain(choices.iter().cloned()).collect();

            let Err(found) = self.run(parts, asked.clone()) else {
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
                let kind = &self.scope.source(column)?.attributes.kind;
                let on_it: Vec<&Asked<'_>> = asked.iter().filter(|asked| asked.test.column == *column).collect();
                let left = |possible: Possible| {
                    let rules = on_it.iter();

                    rules.fold(possible, |possible, asked| possible.narrow(&asked.test.predicate))
                };

                if !left(Possible::of(kind, self.now)?).is_empty() {
                    return None;
                }

                Some(Contradiction {
                    column: column.clone(),
                    rules: on_it.iter().map(|asked| asked.place.clone()).collect(),
                    limited: !left(Possible::unlimited(kind)?).is_empty(),
                })
            })
            .collect()
    }
}

impl<'a> Part<'a> {
    /// Sorts what it comes to once its `and`s are opened: the rules that all have to hold, and
    /// the `or`s, each of which has a branch to choose.
    fn open(self, asked: &mut Vec<Asked<'a>>, choices: &mut Vec<Part<'a>>) {
        match self.condition {
            Resolved::All(_) => {
                for operand in self.operands() {
                    operand.open(asked, choices);
                }
            }
            Resolved::Any(_) => choices.push(self),
            Resolved::Test(test) => asked.push(Asked {
                place: self.place,
                test,
            }),
        }
    }

    /// The conditions of an `and` or an `or`, each at its place.
    fn operands(&self) -> Vec<Part<'a>> {
        let (Resolved::All(operands) | Resolved::Any(operands)) = self.condition else {
            return Vec::new();
        };

        let placed = (0..).zip(operands).map(|(index, condition)| Part {
            place: [self.place.as_slice(), &[index]].concat(),
            condition,
        });

        placed.collect()
    }
}
