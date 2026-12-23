use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{ChoiceOptions, Node, NodeId, NodeKind, NodeType, Placed, Schema, SchemaError, node_mut};

/// A field that picking an option of a choice fills in, from the column of the spreadsheet the
/// options were imported from. The option set that keeps the options has what each of them fills
/// it in with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fill {
    pub node: NodeId,
    /// The place of the column in the spreadsheet, from 0, and what its first row called it.
    pub column: usize,
    #[serde(default)]
    pub header: Option<String>,
}

impl Schema {
    /// What each choice that fills in fields fills in.
    pub fn fills_by_choice(&self) -> HashMap<&NodeId, &[Fill]> {
        Placed::all(&self.nodes)
            .into_iter()
            .map(|placed| (&placed.node.id, placed.node.fills()))
            .filter(|(_, fills)| !fills.is_empty())
            .collect()
    }

    /// Holds what the choices fill in to the schema as a change left it. A fill is kept as long as
    /// its choice takes one option, and its field comes after the choice, in the same repetition if
    /// in any, is seen by no one who doesn't see the choice, and is filled in by no other. One the choice
    /// had in one of the `known` schemas, the first of which is this one before the change, is dropped
    /// when it no longer is, and its choice then counts as changed. Any other one came with the
    /// change, which is refused.
    pub(super) fn settle_fills(&mut self, known: &[&Schema]) -> Result<(), SchemaError> {
        let placed = Placed::all(&self.nodes);
        let had_in = |choice: &NodeId, fill: &Fill| {
            known.iter().position(|schema| {
                let fills = schema.node(choice).map(Node::fills).unwrap_or_default();

                fills.iter().any(|had| had.node == fill.node)
            })
        };

        let mut fills: Vec<(usize, &Fill, Option<usize>)> = (0..)
            .zip(&placed)
            .flat_map(|(index, choice)| choice.node.fills().iter().map(move |fill| (index, fill)))
            .map(|(index, fill)| (index, fill, had_in(&placed[index].node.id, fill)))
            .collect();

        // A field that two choices would fill in stays with the one that did already.
        fills.sort_by_key(|(.., had)| had.unwrap_or(known.len()));

        let mut filled = HashSet::new();
        let mut dropped: Vec<(NodeId, NodeId)> = Vec::new();

        for (index, fill, had) in fills {
            let refusal = match refusal(&placed, index, fill) {
                None if !filled.insert(&fill.node) => Some(SchemaError::AlreadyFilledIn(label(&placed, fill))),
                refusal => refusal,
            };

            match refusal {
                None => {}
                Some(_) if had.is_some() => dropped.push((placed[index].node.id.clone(), fill.node.clone())),
                Some(refusal) => return Err(refusal),
            }
        }

        for (choice, field) in dropped {
            let node = node_mut(&mut self.nodes, &choice)?;

            if let Some(ChoiceOptions::OptionSet { fills, .. }) = node.attributes.kind.options_mut() {
                fills.retain(|fill| fill.node != field);
            }
            node.edits = node.edits.wrapping_add(1);
        }

        Ok(())
    }
}

impl Node {
    /// The fields that picking one of its options fills in, for a choice.
    pub fn fills(&self) -> &[Fill] {
        self.attributes.kind.fills()
    }
}

impl NodeKind {
    /// As `Node::fills`.
    pub fn fills(&self) -> &[Fill] {
        self.options().map(ChoiceOptions::fills).unwrap_or_default()
    }
}

/// What the field is called, or its id once it is gone.
fn label(placed: &[Placed<'_>], fill: &Fill) -> String {
    let field = placed.iter().find(|placed| placed.node.id == fill.node);

    field.map_or_else(|| fill.node.to_string(), |field| field.node.attributes.label.clone())
}

/// What keeps the choice at the index among the nodes of a schema from filling in the field.
fn refusal(placed: &[Placed<'_>], index: usize, fill: &Fill) -> Option<SchemaError> {
    let choice = &placed[index];

    if choice.node.attributes.kind.node_type() != NodeType::Choice {
        return Some(SchemaError::FillsFromSeveralOptions);
    }

    let is_filled_in = placed[index + 1..].iter().any(|field| {
        let (choice_audience, audience) = (choice.node.attributes.audience, field.node.attributes.audience);

        field.node.id == fill.node
            && field.node.attributes.kind.node_type().reads_cells()
            && field.repetition == choice.repetition
            && !choice_audience.is_narrower_than(audience)
    });

    (!is_filled_in).then(|| SchemaError::CantBeFilledIn(label(placed, fill)))
}
