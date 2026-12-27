use std::collections::{HashMap, HashSet};
use std::mem;

use serde::Serialize;

use super::condition::{Column, Scope};
use super::{Fillable, Node, NodeId, Placed, Schema, Unit, node_mut};

/// The schemas a form went through as one, for what spans them, such as a table of applications
/// that each answer one of them: the latest schema, along with the nodes the earlier ones had and
/// it no longer has, each where it last was. It is only read: it may hold more nodes than a
/// schema can, and nest them deeper.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AggregateSchema {
    nodes: Vec<Node>,
    /// The nodes the latest schema no longer has.
    removed: HashSet<NodeId>,
}

/// Something one of the schemas of an aggregate asks to be filled in.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AggregateFillable<'a> {
    #[serde(flatten)]
    pub fillable: Fillable<'a>,
    /// Whether the latest schema no longer asks for it.
    pub removed: bool,
}

impl AggregateSchema {
    /// Brings the schemas together, from the earliest to the latest. Nodes are followed by their
    /// ids, so one that several schemas have is as the latest of them has it.
    pub fn of<'a>(schemas: impl IntoIterator<Item = &'a Schema>) -> Self {
        let mut aggregate = Self::default();

        for schema in schemas {
            aggregate.advance_to(schema);
        }

        aggregate
    }

    /// What there is or was to fill in, in the order of the aggregate: see `Schema::fillable_nodes`.
    pub fn fillable_nodes(&self) -> Vec<AggregateFillable<'_>> {
        Placed::fillable(&self.nodes)
            .into_iter()
            .map(|fillable| AggregateFillable {
                removed: self.removed.contains(fillable.id),
                fillable,
            })
            .collect()
    }

    /// Every node, in the order of the aggregate, with where it is.
    pub fn placed(&self) -> Vec<Placed<'_>> {
        Placed::all(&self.nodes)
    }

    /// The nodes whose answers tell what the nodes show: the nodes, those that hold them, a
    /// repetition holding its rows, and the sources of their conditions, then those of these, until
    /// none is added. A condition only looks at the fields ahead of its node and a hidden source
    /// has no answer, so the answers of the others only tell whether the others are hidden.
    pub fn needed_for<'a>(&self, nodes: impl IntoIterator<Item = &'a NodeId>) -> HashSet<NodeId> {
        let placed = self.placed();
        let places: HashMap<&NodeId, &Placed> = placed.iter().map(|place| (&place.node.id, place)).collect();
        let mut needed = HashSet::new();
        let mut next: Vec<&NodeId> = nodes.into_iter().collect();

        while let Some(id) = next.pop() {
            let Some(place) = places.get(id) else {
                continue;
            };

            if !needed.insert(id.clone()) {
                continue;
            }

            next.extend(place.parent);
            if let Some(condition) = &place.node.attributes.condition {
                next.extend(condition.sources().into_iter().map(|Column::Node(source)| source));
            }
        }

        needed
    }

    fn advance_to(&mut self, schema: &Schema) {
        let former = mem::replace(&mut self.nodes, schema.nodes.clone());
        let kept = Placed::all(&schema.nodes)
            .into_iter()
            .map(|placed| &placed.node.id)
            .collect();

        self.removed.clear();
        self.restore(&former, None, &kept);
        self.recount(&former);
    }

    /// Counts the numbers in the conditions of the nodes that are gone in the units their sources
    /// have by now, as those of the others were when the units changed.
    fn recount(&mut self, former: &[Node]) {
        let former = Placed::all(former).into_iter();
        let units: HashMap<&NodeId, Unit> = former
            .filter_map(|placed| Some((&placed.node.id, placed.node.attributes.kind.unit()?)))
            .collect();
        let placed = self.placed();
        let mut recounted = Vec::new();

        for (index, Placed { node, .. }) in placed.iter().enumerate() {
            if self.removed.contains(&node.id)
                && let Some(mut condition) = node.attributes.condition.clone()
                && condition.recount(&Scope::at(&placed, index), &units)
            {
                recounted.push((node.id.clone(), condition));
            }
        }

        for (id, condition) in recounted {
            if let Ok(node) = node_mut(&mut self.nodes, &id) {
                node.attributes.condition = Some(condition);
            }
        }
    }

    /// Puts back the nodes that are gone from among the former ones, and from what they held. One
    /// goes back into the node that held it, wherever that is by now, after the nearest of the
    /// nodes it followed that is still there. What it held and is gone too goes back into it.
    fn restore(&mut self, former: &[Node], parent: Option<&NodeId>, kept: &HashSet<&NodeId>) {
        for (index, node) in former.iter().enumerate() {
            if !kept.contains(&node.id) {
                let siblings = match parent {
                    None => Some(&mut self.nodes),
                    Some(parent) => node_mut(&mut self.nodes, parent)
                        .ok()
                        .map(|parent| &mut parent.children),
                };

                // It always is: the parent was either kept or put back ahead of what it held.
                if let Some(siblings) = siblings {
                    let after = former[..index]
                        .iter()
                        .rev()
                        .find_map(|earlier| siblings.iter().position(|sibling| sibling.id == earlier.id));

                    siblings.insert(
                        after.map_or(0, |after| after + 1),
                        Node {
                            id: node.id.clone(),
                            edits: node.edits,
                            first_unit: node.first_unit,
                            attributes: node.attributes.clone(),
                            children: Vec::new(),
                        },
                    );
                    self.removed.insert(node.id.clone());
                }
            }

            self.restore(&node.children, Some(&node.id), kept);
        }
    }
}
