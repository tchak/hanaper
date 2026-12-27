use std::collections::{HashMap, HashSet};
use std::iter;

use laravel::time::civil;
use serde::Serialize;

use super::condition::{Column, SetOption};
use super::{
    Audience, ChoiceOptions, Condition, Fill, FillingOption, Node, NodeAttributes, NodeId, NodeKind, NoticeLevel,
    Placed, Schema, SetVersion, Unit,
};

/// What changed from one schema to another, a node at a time: the nodes of the new schema that
/// were added, moved or given other properties, in its order, then the ones that are gone, in
/// the order they had. Two schemas that ask for the same form have an empty one.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SchemaDiff(Vec<NodeChange>);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NodeChange {
    pub id: NodeId,
    /// The labels of the nodes that hold it, from the top of the schema.
    pub path: Vec<String>,
    /// The node as the new schema has it, or as the old one had it once it is gone.
    #[serde(flatten)]
    pub attributes: NodeAttributes,
    /// The fields its condition looks at, as the schema it is told from has them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub condition_sources: Vec<ConditionSource>,
    #[serde(flatten)]
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    Added,
    Removed,
    Changed {
        /// Whether it went to another node, or to another place among the nodes it stayed with.
        moved: bool,
        properties: Vec<PropertyChange>,
    },
}

/// A property of a node that isn't what it was. The options of a choice are told apart by their
/// ids, so one that was renamed isn't one removed and another added.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "property", rename_all = "snake_case")]
pub enum PropertyChange {
    Label(Values<String>),
    Description(Values<Option<String>>),
    Audience(Values<Audience>),
    ReadOnly(Values<bool>),
    /// The properties of two types don't compare, but for the two types of texts, of numbers,
    /// of dates and of choices: otherwise only the types are told.
    Type(Values<NodeKind>),
    Required(Values<bool>),
    MaxLength(Values<Option<u32>>),
    /// The bounds of a number are counted in its unit: in the one it had before, and in the one
    /// it has after.
    Unit(Values<Option<Unit>>),
    Min(Values<Option<Bound>>),
    Max(Values<Option<Bound>>),
    Past(Values<bool>),
    Positive(Values<bool>),
    Level(Values<NoticeLevel>),
    OptionAdded {
        label: String,
    },
    OptionRemoved {
        label: String,
    },
    OptionLabel(Values<String>),
    OptionValue {
        label: String,
        before: Option<String>,
        after: Option<String>,
    },
    OptionsReordered,
    /// How many more options changed the same way than are told one by one, for a choice whose
    /// options an option set keeps.
    OtherOptions {
        change: OptionChange,
        count: usize,
    },
    /// The options come from another option set, or no longer from the schema itself: all that
    /// two schemas tell of them. See `OptionChanges`.
    OptionsSource,
    /// Picking an option of the choice fills in another field, or no longer does. The field is
    /// named by its label, and the column it is filled in from by what its spreadsheet called it.
    Filled {
        id: NodeId,
        label: String,
        header: Option<String>,
    },
    Unfilled {
        id: NodeId,
        label: String,
    },
    /// What picking the option fills the other fields in with.
    OptionFills {
        label: String,
    },
    Condition(Values<Option<DescribedCondition>>),
}

/// A way an option of a choice changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionChange {
    Added,
    Removed,
    Renamed,
    Revalued,
    /// It fills in other fields with something else.
    Refilled,
}

/// What changed of the options of the choices that `Schema::choices_compared` tells of, by
/// choice: the schemas only name the option sets that keep them.
pub type OptionChanges = HashMap<NodeId, Vec<PropertyChange>>;

/// When a node is shown, with the fields its rules look at as its schema has them, in the order
/// the rules have them: what it takes to spell the condition out.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DescribedCondition {
    pub condition: Condition,
    pub sources: Vec<ConditionSource>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ConditionSource {
    pub id: NodeId,
    pub label: String,
    #[serde(flatten)]
    pub kind: NodeKind,
}

/// A bound of a number or of a date. One of a date is written out, `2024-05-10`, and one of a
/// moment as well, `2024-05-10T14:30:00`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Bound {
    Number(f64),
    Date(civil::Date),
    DateTime(civil::DateTime),
}

/// What a property was and what it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Values<T> {
    pub before: T,
    pub after: T,
}

impl Schema {
    /// What it takes to make this schema the other one. Nodes are followed by their ids, so one
    /// that changed in every way is still the same node.
    pub fn diff(&self, after: &Schema) -> SchemaDiff {
        self.diff_with(after, &OptionChanges::new())
    }

    /// The choices of both schemas whose options an option set keeps, in one or in the other,
    /// and that don't name the same options: each with those it had and those it has.
    pub fn choices_compared<'a>(
        &'a self,
        after: &'a Schema,
    ) -> Vec<(&'a NodeId, &'a ChoiceOptions, &'a ChoiceOptions)> {
        let before = Placed::all(&self.nodes);
        let was: HashMap<&NodeId, &Node> = before.iter().map(|placed| (&placed.node.id, placed.node)).collect();

        Placed::all(&after.nodes)
            .into_iter()
            .filter_map(|now| {
                let then = was.get(&now.node.id)?;
                let (_, had) = choice(&then.attributes.kind)?;
                let (_, has) = choice(&now.node.attributes.kind)?;

                (had != has && !is_listed(had, has)).then_some((&now.node.id, had, has))
            })
            .collect()
    }

    /// As `diff`, with what changed of the options that option sets keep.
    pub fn diff_with(&self, after: &Schema, options: &OptionChanges) -> SchemaDiff {
        let before = Placed::all(&self.nodes);
        let was: HashMap<&NodeId, &Placed> = before.iter().map(|placed| (&placed.node.id, placed)).collect();

        let mut reordered = HashSet::new();
        reorder(&after.nodes, &self.nodes, &was, &mut reordered);

        let after = Placed::all(&after.nodes);
        let is: HashMap<&NodeId, &Placed> = after.iter().map(|placed| (&placed.node.id, placed)).collect();

        let mut changes = Vec::new();

        for now in &after {
            let change = match was.get(&now.node.id) {
                None => Change::Added,
                Some(then) => {
                    let moved = then.parent != now.parent || reordered.contains(&now.node.id);
                    let options = options.get(&now.node.id);
                    let mut properties = property_changes(&then.node.attributes, &now.node.attributes, options);
                    properties.extend(fill_changes(then.node, now.node, &was, &is));
                    // A field that was only renamed, or given other options, makes for no other condition.
                    let conditions = values(&then.node.attributes.condition, &now.node.attributes.condition);
                    properties.extend(conditions.map(|Values { before, after }| {
                        PropertyChange::Condition(Values {
                            before: before.map(|condition| described(condition, &was)),
                            after: after.map(|condition| described(condition, &is)),
                        })
                    }));

                    if !moved && properties.is_empty() {
                        continue;
                    }

                    Change::Changed { moved, properties }
                }
            };

            changes.push(now.changed(change, &is));
        }

        let removed = before.iter().filter(|then| !is.contains_key(&then.node.id));
        changes.extend(removed.map(|then| then.changed(Change::Removed, &was)));

        SchemaDiff(changes)
    }
}

impl SchemaDiff {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn changes(&self) -> &[NodeChange] {
        &self.0
    }

    /// The options of option sets that the conditions told with the changes name.
    pub fn set_options_named(&self) -> HashSet<SetOption> {
        let mut named = HashSet::new();

        for change in &self.0 {
            if let Some(condition) = &change.attributes.condition {
                name_set_options(condition, &change.condition_sources, &mut named);
            }

            let Change::Changed { properties, .. } = &change.change else {
                continue;
            };

            for property in properties {
                if let PropertyChange::Condition(Values { before, after }) = property {
                    for described in [before, after].into_iter().flatten() {
                        name_set_options(&described.condition, &described.sources, &mut named);
                    }
                }
            }
        }

        named
    }
}

/// Adds the options of option sets that the condition names, given the fields it looks at.
fn name_set_options(condition: &Condition, sources: &[ConditionSource], named: &mut HashSet<SetOption>) {
    let sets: HashMap<NodeId, SetVersion> = sources
        .iter()
        .filter_map(|source| Some((source.id.clone(), source.kind.option_set()?)))
        .collect();

    condition.name_set_options(&sets, named);
}

impl Placed<'_> {
    /// The change to the node, told among the nodes of the schema it is in.
    fn changed(&self, change: Change, nodes: &HashMap<&NodeId, &Placed>) -> NodeChange {
        let condition = self.node.attributes.condition.as_ref();

        NodeChange {
            id: self.node.id.clone(),
            path: self.path.iter().map(|&label| label.to_owned()).collect(),
            attributes: self.node.attributes.clone(),
            condition_sources: condition.map(|condition| sources(condition, nodes)).unwrap_or_default(),
            change,
        }
    }
}

/// Finds the nodes that changed places among those they stayed with: the fewest that had to move
/// to give the nodes that were `formerly` there together the order they have now.
fn reorder<'a>(
    nodes: &'a [Node],
    formerly: &[Node],
    was: &HashMap<&NodeId, &Placed>,
    reordered: &mut HashSet<&'a NodeId>,
) {
    let stayed: Vec<(&NodeId, usize)> = nodes
        .iter()
        .filter_map(|node| Some((&node.id, formerly.iter().position(|former| former.id == node.id)?)))
        .collect();
    let positions: Vec<usize> = stayed.iter().map(|(_, position)| *position).collect();
    let in_place = longest_ascent(&positions);

    for (index, (id, _)) in stayed.into_iter().enumerate() {
        if !in_place.contains(&index) {
            reordered.insert(id);
        }
    }

    for node in nodes {
        let formerly = was.get(&node.id).map_or(&[][..], |then| &then.node.children);

        reorder(&node.children, formerly, was, reordered);
    }
}

/// The indices of the numbers that make the longest run going up, which the others break.
fn longest_ascent(numbers: &[usize]) -> HashSet<usize> {
    let mut lengths = vec![1; numbers.len()];
    let mut previous = vec![None; numbers.len()];

    for index in 0..numbers.len() {
        for earlier in 0..index {
            if numbers[earlier] < numbers[index] && lengths[earlier] >= lengths[index] {
                lengths[index] = lengths[earlier] + 1;
                previous[index] = Some(earlier);
            }
        }
    }

    let last = (0..numbers.len()).max_by_key(|&index| lengths[index]);

    iter::successors(last, |&index| previous[index]).collect()
}

/// The fields that picking an option of the choice fills in from now on, and those it no longer
/// does, as the schemas they are told from have them.
fn fill_changes(
    before: &Node,
    after: &Node,
    was: &HashMap<&NodeId, &Placed>,
    is: &HashMap<&NodeId, &Placed>,
) -> Vec<PropertyChange> {
    let missing_from = |fills: &[Fill], fill: &Fill| !fills.iter().any(|other| other.node == fill.node);
    let label = |nodes: &HashMap<&NodeId, &Placed>, fill: &Fill| {
        let field = nodes.get(&fill.node)?;

        Some(field.node.attributes.label.clone())
    };

    let filled = after
        .fills()
        .iter()
        .filter(|fill| missing_from(before.fills(), fill))
        .filter_map(|fill| {
            Some(PropertyChange::Filled {
                id: fill.node.clone(),
                label: label(is, fill)?,
                header: fill.column.as_ref().and_then(|column| column.header.clone()),
            })
        });
    let unfilled = before
        .fills()
        .iter()
        .filter(|fill| missing_from(after.fills(), fill))
        .filter_map(|fill| {
            Some(PropertyChange::Unfilled {
                id: fill.node.clone(),
                label: label(was, fill)?,
            })
        });

    filled.chain(unfilled).collect()
}

fn values<T: Clone + PartialEq>(before: &T, after: &T) -> Option<Values<T>> {
    (before != after).then(|| Values {
        before: before.clone(),
        after: after.clone(),
    })
}

fn property_changes(
    before: &NodeAttributes,
    after: &NodeAttributes,
    options: Option<&Vec<PropertyChange>>,
) -> Vec<PropertyChange> {
    let mut changes = Vec::new();

    changes.extend(values(&before.label, &after.label).map(PropertyChange::Label));
    changes.extend(values(&before.description, &after.description).map(PropertyChange::Description));
    changes.extend(values(&before.audience, &after.audience).map(PropertyChange::Audience));
    changes.extend(values(&before.read_only, &after.read_only).map(PropertyChange::ReadOnly));
    changes.extend(kind_changes(&before.kind, &after.kind, options));

    changes
}

/// The condition with the fields it looks at, given the nodes of the schema it is from.
pub(super) fn described_among(condition: Condition, placed: &[Placed]) -> DescribedCondition {
    described(
        condition,
        &placed.iter().map(|placed| (&placed.node.id, placed)).collect(),
    )
}

/// The condition with the fields it looks at, among the nodes of the schema it is from.
fn described(condition: Condition, nodes: &HashMap<&NodeId, &Placed>) -> DescribedCondition {
    let sources = sources(&condition, nodes);

    DescribedCondition { condition, sources }
}

/// The fields the condition looks at, each once, as the schema of the nodes has them.
fn sources(condition: &Condition, nodes: &HashMap<&NodeId, &Placed>) -> Vec<ConditionSource> {
    let mut sources: Vec<ConditionSource> = Vec::new();

    for Column::Node(id) in condition.sources() {
        if let Some(placed) = nodes.get(id)
            && !sources.iter().any(|source| source.id == *id)
        {
            sources.push(ConditionSource {
                id: id.clone(),
                label: placed.node.attributes.label.clone(),
                kind: placed.node.attributes.kind.clone(),
            });
        }
    }

    sources
}

fn kind_changes(before: &NodeKind, after: &NodeKind, options: Option<&Vec<PropertyChange>>) -> Vec<PropertyChange> {
    use NodeKind::{Boolean, FieldSet, Notice, Page, Repetition, Section};

    let mut changes = Vec::new();
    let required = |was: &bool, is: &bool| values(was, is).map(PropertyChange::Required);

    if let (Some(was), Some(is)) = (Bounded::of(before), Bounded::of(after))
        && was.is_date() == is.is_date()
    {
        if before.node_type() != after.node_type() {
            changes.extend(values(before, after).map(PropertyChange::Type));
        }
        changes.extend(required(&was.required, &is.required));
        if let (Some(was_past), Some(past)) = (was.past, is.past) {
            changes.extend(values(&was_past, &past).map(PropertyChange::Past));
        }
        changes.extend(values(&was.positive, &is.positive).map(PropertyChange::Positive));
        changes.extend(values(&was.unit, &is.unit).map(PropertyChange::Unit));
        changes.extend(values(&was.min, &is.min).map(PropertyChange::Min));
        changes.extend(values(&was.max, &is.max).map(PropertyChange::Max));

        return changes;
    }

    if let (Some((was_required, was_options)), Some((is_required, is_options))) = (choice(before), choice(after)) {
        if before.node_type() != after.node_type() {
            changes.extend(values(before, after).map(PropertyChange::Type));
        }
        changes.extend(required(was_required, is_required));
        changes.extend(match options {
            Some(told) => told.clone(),
            None => option_changes(was_options, is_options),
        });

        return changes;
    }

    if let (Some((was_required, was_max_length)), Some((is_required, max_length))) = (text(before), text(after)) {
        if before.node_type() != after.node_type() {
            changes.extend(values(before, after).map(PropertyChange::Type));
        }
        changes.extend(required(was_required, is_required));
        changes.extend(values(was_max_length, max_length).map(PropertyChange::MaxLength));

        return changes;
    }

    match (before, after) {
        (Page, Page) | (Section, Section) | (Repetition, Repetition) | (FieldSet, FieldSet) => {}
        (Notice { level: was }, Notice { level }) => changes.extend(values(was, level).map(PropertyChange::Level)),
        (Boolean { required: was_required }, Boolean { required: is_required }) => {
            changes.extend(required(was_required, is_required));
        }
        _ => changes.extend(values(before, after).map(PropertyChange::Type)),
    }

    changes
}

/// What the types of numbers have in common, and what the types of dates have: those of one kind
/// compare from one type to the other.
struct Bounded {
    required: bool,
    /// None for a number.
    past: Option<bool>,
    /// Never so for a date.
    positive: bool,
    /// None for a date.
    unit: Option<Unit>,
    min: Option<Bound>,
    max: Option<Bound>,
}

impl Bounded {
    fn of(kind: &NodeKind) -> Option<Bounded> {
        // Exact: the bounds of an integer are ones a browser's numbers hold.
        let whole = |bound: &Option<i64>| bound.map(|bound| Bound::Number(bound as f64));
        let decimal = |bound: &Option<f64>| bound.map(Bound::Number);
        let date = |bound: &Option<civil::Date>| bound.map(Bound::Date);
        let moment = |bound: &Option<civil::DateTime>| bound.map(Bound::DateTime);

        let (required, past, min, max) = match kind {
            NodeKind::Integer { required, min, max, .. } => (required, None, whole(min), whole(max)),
            NodeKind::Float { required, min, max, .. } => (required, None, decimal(min), decimal(max)),
            NodeKind::Date {
                required,
                past,
                min,
                max,
            } => (required, Some(*past), date(min), date(max)),
            NodeKind::DateTime {
                required,
                past,
                min,
                max,
            } => (required, Some(*past), moment(min), moment(max)),
            _ => return None,
        };

        Some(Bounded {
            required: *required,
            past,
            positive: matches!(
                kind,
                NodeKind::Integer { positive: true, .. } | NodeKind::Float { positive: true, .. }
            ),
            unit: kind.unit(),
            min,
            max,
        })
    }

    fn is_date(&self) -> bool {
        self.past.is_some()
    }
}

/// What the types of texts have in common, which compares from one type to the other.
fn text(kind: &NodeKind) -> Option<(&bool, &Option<u32>)> {
    match kind {
        NodeKind::Text { required, max_length } | NodeKind::TextLong { required, max_length } => {
            Some((required, max_length))
        }
        _ => None,
    }
}

/// What the types of choices have in common, which compares from one type to the other.
fn choice(kind: &NodeKind) -> Option<(&bool, &ChoiceOptions)> {
    match kind {
        NodeKind::Choice { required, options } | NodeKind::ChoiceList { required, options } => {
            Some((required, options))
        }
        _ => None,
    }
}

/// Whether both choices list their options themselves, and so tell what changed of them.
fn is_listed(before: &ChoiceOptions, after: &ChoiceOptions) -> bool {
    matches!(
        (before, after),
        (ChoiceOptions::Inline { .. }, ChoiceOptions::Inline { .. })
    )
}

/// Whether both choices go by the same version of an option set, whatever they fill in from it.
fn is_same_set(before: &ChoiceOptions, after: &ChoiceOptions) -> bool {
    before.set().is_some() && before.set() == after.set()
}

/// The fields that picking an option fills in after a change as it did before.
pub(in crate::models) fn filled_in_both<'a>(
    before: &'a ChoiceOptions,
    after: &'a ChoiceOptions,
) -> impl Iterator<Item = &'a NodeId> {
    let was_filled = |fill: &&Fill| before.fills().iter().any(|was| was.node == fill.node);

    after.fills().iter().filter(was_filled).map(|fill| &fill.node)
}

fn option_changes(before: &ChoiceOptions, after: &ChoiceOptions) -> Vec<PropertyChange> {
    let filled: Vec<&NodeId> = filled_in_both(before, after).collect();
    let (ChoiceOptions::Inline { items: before, .. }, ChoiceOptions::Inline { items: after, .. }) = (before, after)
    else {
        return match is_same_set(before, after) {
            true => Vec::new(),
            false => vec![PropertyChange::OptionsSource],
        };
    };

    let mut changes = Vec::new();

    for FillingOption { option, cells } in after {
        let Some(FillingOption {
            option: former,
            cells: former_cells,
        }) = before.iter().find(|former| former.option.id == option.id)
        else {
            changes.push(PropertyChange::OptionAdded {
                label: option.label.clone(),
            });
            continue;
        };

        changes.extend(values(&former.label, &option.label).map(PropertyChange::OptionLabel));

        if former.value != option.value {
            changes.push(PropertyChange::OptionValue {
                label: option.label.clone(),
                before: former.value.clone(),
                after: option.value.clone(),
            });
        }

        if filled.iter().any(|field| former_cells.get(field) != cells.get(field)) {
            changes.push(PropertyChange::OptionFills {
                label: option.label.clone(),
            });
        }
    }

    let removed = before.iter().filter(|former| !is_among(former, after));
    changes.extend(removed.map(|former| PropertyChange::OptionRemoved {
        label: former.option.label.clone(),
    }));

    let kept_before = before.iter().filter(|former| is_among(former, after));
    let kept_after = after.iter().filter(|item| is_among(item, before));

    if !kept_before
        .map(|former| &former.option.id)
        .eq(kept_after.map(|item| &item.option.id))
    {
        changes.push(PropertyChange::OptionsReordered);
    }

    changes
}

fn is_among(item: &FillingOption, items: &[FillingOption]) -> bool {
    items.iter().any(|other| other.option.id == item.option.id)
}
