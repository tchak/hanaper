use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use serde::{Deserialize, Serialize};

use super::{
    CellError, ChoiceOption, ChoiceOptions, Node, NodeId, NodeKind, NodeType, Placed, Schema, SchemaError, node_mut,
};
use crate::text;

/// A field that picking an option of a choice fills in. What each option fills it in with goes
/// with the option, wherever it is kept: see `Cells`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fill {
    pub node: NodeId,
    /// The column of the spreadsheet it is filled in from. None when what fills it in was typed in
    /// the form of the choice.
    pub column: Option<FillColumn>,
}

/// A column of the spreadsheet that the options of a choice were imported from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillColumn {
    /// Its place, from 0.
    pub index: usize,
    /// What the first row called it, if it named the columns.
    pub header: Option<String>,
}

/// What picking an option fills in other fields with, by field: as the cells of a spreadsheet, the
/// way they were written. What a field makes of its cell is up to the type it has by the time it is
/// filled in: see `NodeKind::read`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, db::Json)]
#[serde(transparent)]
pub struct Cells(BTreeMap<NodeId, String>);

/// An option with what picking it fills in other fields with. Whoever picks one is only told the
/// option: a field it fills in may be for the reviewers only.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillingOption {
    #[serde(flatten)]
    pub option: ChoiceOption,
    #[serde(default, skip_serializing_if = "Cells::is_empty")]
    pub cells: Cells,
}

/// A cell that the form of a choice gives an option, and that the field it is for can't take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedCell {
    /// The place of the option in the form, from 0.
    pub option: usize,
    pub field: NodeId,
    pub error: CellError,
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

            if let Some(options) = node.attributes.kind.options_mut() {
                options.retain_fills(|fill| fill.node != field);
            }
            node.edits = node.edits.wrapping_add(1);
        }

        Ok(())
    }

    /// What the options a form lists fill the fields in with that these can't take. A field that
    /// can't be filled in at all is left for `settle_fills` to refuse, and a choice for whoever
    /// knows its options: see `FormOptions::settle`.
    pub(in crate::models) fn refused_cells(&self, options: &[FillingOption], fills: &[Fill]) -> Vec<RefusedCell> {
        let fields: Vec<&Node> = fills
            .iter()
            .filter_map(|fill| self.node(&fill.node))
            .filter(|field| field.attributes.kind.node_type().reads_cells())
            .collect();
        options
            .iter()
            .enumerate()
            .flat_map(|(place, option)| fields.iter().map(move |field| (place, option, field)))
            .filter_map(|(place, option, field)| {
                let error = field.attributes.kind.read(option.cells.get(&field.id)?).err()?;

                Some(RefusedCell {
                    option: place,
                    field: field.id.clone(),
                    error,
                })
            })
            .collect()
    }

    /// Writes what the options of an import fill the fields in with as the form of a choice does,
    /// for a choice that lists them. What a field can't take is left out, as the import tells.
    pub(in crate::models) fn tidy_cells(&self, options: &mut [FillingOption]) {
        for FillingOption { cells, .. } in options {
            cells.0 = std::mem::take(&mut cells.0)
                .into_iter()
                .filter_map(|(field, cell)| {
                    let kind = &self.node(&field)?.attributes.kind;

                    // A choice has the option that its cell names by the time it is filled in.
                    if kind.node_type() == NodeType::Choice {
                        return Some((field, cell));
                    }

                    Some((field, kind.read(&cell).ok()?.written()?))
                })
                .collect();
        }
    }
}

impl ChoiceOptions {
    /// Options that the choice lists itself, and that fill in no other field.
    pub fn inline(options: impl IntoIterator<Item = ChoiceOption>) -> ChoiceOptions {
        ChoiceOptions::Inline {
            items: options.into_iter().map(FillingOption::from).collect(),
            fills: Vec::new(),
        }
    }

    /// Options that the choice lists itself, and that fill in the fields. What they have for any
    /// other field is left out.
    pub fn listing(items: Vec<FillingOption>, fills: Vec<Fill>) -> ChoiceOptions {
        let mut options = ChoiceOptions::Inline { items, fills };
        options.retain_fills(|_| true);

        options
    }

    /// The fields that picking one of the options fills in.
    pub fn fills(&self) -> &[Fill] {
        match self {
            ChoiceOptions::Inline { fills, .. } | ChoiceOptions::OptionSet { fills, .. } => fills,
        }
    }

    /// Has the options fill in no other field than those that are kept. An option set still has what
    /// they filled the others in with, which its versions may have in common.
    pub(in crate::models) fn retain_fills(&mut self, is_kept: impl Fn(&Fill) -> bool) {
        match self {
            ChoiceOptions::Inline { items, fills } => {
                fills.retain(is_kept);
                items.iter_mut().for_each(|item| item.cells.retain_for(fills));
            }
            ChoiceOptions::OptionSet { fills, .. } => fills.retain(is_kept),
        }
    }

    /// Leaves out what the options fill in other fields with, but for the read-only ones, which are
    /// only told to be filled in: as whoever picks one of them is told.
    pub(super) fn conceal_fills(&mut self, read_only: &HashSet<&NodeId>) {
        self.retain_fills(|fill| read_only.contains(&fill.node));

        if let ChoiceOptions::Inline { items, .. } = self {
            items.iter_mut().for_each(|item| item.cells = Cells::default());
        }

        let (ChoiceOptions::Inline { fills, .. } | ChoiceOptions::OptionSet { fills, .. }) = self;
        fills.iter_mut().for_each(|fill| fill.column = None);
    }
}

impl Cells {
    /// What the field is filled in with, if with anything.
    pub fn get(&self, node: &NodeId) -> Option<&str> {
        self.0.get(node).map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Keeps what there is for the fields only.
    pub(in crate::models) fn retain_for(&mut self, fills: &[Fill]) {
        self.0.retain(|node, _| fills.iter().any(|fill| fill.node == *node));
    }

    /// Keeps the cells that are to be, each given with its field.
    pub(in crate::models) fn retain(&mut self, mut keep: impl FnMut(&NodeId, &str) -> bool) {
        self.0.retain(|field, cell| keep(field, cell));
    }

    /// Leaves out what there is for the fields.
    pub(in crate::models) fn without(mut self, fields: &[&NodeId]) -> Self {
        self.0.retain(|field, _| !fields.contains(&field));

        self
    }
}

/// A blank cell is as good as none.
impl FromIterator<(NodeId, String)> for Cells {
    fn from_iter<Written: IntoIterator<Item = (NodeId, String)>>(written: Written) -> Self {
        let written = written.into_iter().filter(|(_, cell)| !text::is_invisible(cell));

        Cells(written.collect())
    }
}

impl From<ChoiceOption> for FillingOption {
    fn from(option: ChoiceOption) -> Self {
        FillingOption {
            option,
            cells: Cells::default(),
        }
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
            && field.node.attributes.kind.node_type().can_be_filled_in()
            && field.repetition == choice.repetition
            && !choice_audience.is_narrower_than(audience)
    });

    (!is_filled_in).then(|| SchemaError::CantBeFilledIn(label(placed, fill)))
}
