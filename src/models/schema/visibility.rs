use std::collections::{HashMap, HashSet};

use super::condition::{Column, Scope, Value, Values};
use super::{AggregateSchema, NodeId, Placed, Schema};
use crate::models::RowId;

/// The answers the conditions of a schema are held to.
pub trait Answered {
    /// The rows of the repetition, in their order.
    fn rows(&self, repetition: &NodeId) -> &[RowId];

    /// What was answered to the field, in the row for a field in a repetition, whether the field
    /// is shown or not.
    fn value(&self, field: &NodeId, row: Option<&RowId>) -> Option<Value>;
}

/// The nodes that answers hide, each with its row for a node in a repetition.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hidden(HashMap<NodeId, HiddenIn>);

/// Where a node is hidden: outside any row, or in the rows of its repetition.
#[derive(Clone, Debug, Default, PartialEq)]
struct HiddenIn {
    outside_rows: bool,
    rows: HashSet<RowId>,
}

impl Hidden {
    pub fn contains(&self, node: &NodeId, row: Option<&RowId>) -> bool {
        self.0.get(node).is_some_and(|hidden| match row {
            Some(row) => hidden.rows.contains(row),
            None => hidden.outside_rows,
        })
    }

    fn insert(&mut self, node: &NodeId, row: Option<&RowId>) {
        let hidden = self.0.entry(node.clone()).or_default();

        match row {
            Some(row) => {
                hidden.rows.insert(row.clone());
            }
            None => hidden.outside_rows = true,
        }
    }
}

/// What answers are read against: the nodes of a schema, or of the aggregate of a form's
/// schemas, in their order.
pub trait Layout {
    /// Every node, in its order, with where it is.
    fn placed(&self) -> Vec<Placed<'_>>;

    /// What the answers hide: the nodes whose condition doesn't hold of the answers that are
    /// shown, and what such a node holds. A node in a repetition is hidden or shown in each row
    /// of its own, by the answers of that row. A condition only looks at the fields ahead of its
    /// node, so a single pass in the order of the schema settles each field before anything
    /// that depends on it. A condition that can't be resolved hides nothing: a published schema
    /// has none, but an aggregate may: a removed node whose source a later schema moved below it.
    fn hidden(&self, answers: &impl Answered) -> Hidden {
        let placed = self.placed();
        let repetitions: HashMap<&NodeId, Option<&NodeId>> =
            placed.iter().map(|place| (&place.node.id, place.repetition)).collect();
        let mut hidden = Hidden::default();

        for (index, place) in placed.iter().enumerate() {
            let condition = place
                .node
                .attributes
                .condition
                .as_ref()
                .and_then(|condition| condition.check(&Scope::at(&placed, index)).ok());
            let rows: Vec<Option<&RowId>> = match place.repetition {
                Some(repetition) => answers.rows(repetition).iter().map(Some).collect(),
                None => vec![None],
            };

            for row in rows {
                // A repetition is outside its own rows.
                let held_by_hidden = place.parent.is_some_and(|parent| {
                    let row = row.filter(|_| place.repetition != Some(parent));

                    hidden.contains(parent, row)
                });
                let holds = condition.as_ref().is_none_or(|condition| {
                    condition.holds(&InRow {
                        answers,
                        row,
                        hidden: &hidden,
                        repetitions: &repetitions,
                    })
                });

                if held_by_hidden || !holds {
                    hidden.insert(&place.node.id, row);
                }
            }
        }

        hidden
    }
}

impl Layout for Schema {
    fn placed(&self) -> Vec<Placed<'_>> {
        Schema::placed(self)
    }
}

impl Layout for AggregateSchema {
    fn placed(&self) -> Vec<Placed<'_>> {
        AggregateSchema::placed(self)
    }
}

/// The answers as the condition of a node sees them in a row: a field of the row's repetition
/// is read in that row, and one that is hidden has no answer.
struct InRow<'a, A> {
    answers: &'a A,
    row: Option<&'a RowId>,
    hidden: &'a Hidden,
    repetitions: &'a HashMap<&'a NodeId, Option<&'a NodeId>>,
}

impl<A: Answered> Values for InRow<'_, A> {
    fn value(&self, column: &Column) -> Option<Value> {
        let Column::Node(id) = column;
        let row = self
            .row
            .filter(|_| self.repetitions.get(id).copied().flatten().is_some());

        match self.hidden.contains(id, row) {
            true => None,
            false => self.answers.value(id, row),
        }
    }
}
