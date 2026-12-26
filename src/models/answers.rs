//! The answers of an application, stored as atoms written in changesets: see design/atoms.md.

use std::collections::{HashMap, HashSet};

use laravel::db::{self, col};
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::models::schema::condition::{Column, Scope, Value, Values};
use crate::models::schema::{Answered, Condition, Hidden, Layout, NodeId, NodeKind, NodeType};
use crate::models::{Application, ItemId, RowId};

mod atom;
mod changeset;
mod fill;
mod link;
mod merge;
mod projection;
mod sent;
pub mod validation;

pub use atom::{Answer, ApplicationAtom, AtomData, AtomKind, FilledFrom, Filling, RowMarker};
pub use changeset::{ApplicationChangeset, ChangesetKind};
pub use fill::{FilledFields, FilledIn};
pub use link::LinkAnswers;
pub use merge::{Conflict, Merge, Overlay};
pub use projection::Shown;
pub use sent::{FieldKey, RowRef};

/// What an atom is the latest of: its node, its row for a node in a repetition, and its item.
type Key = (NodeId, Option<RowId>, Option<ItemId>);

/// The atoms of an application that a view shows, one per key: those of main, as it is now or
/// as it was, with those of an editor's buffers in their place.
#[derive(Clone, Debug)]
pub struct Answers {
    read_at: Timestamp,
    sequence: i32,
    atoms: HashMap<Key, ApplicationAtom>,
}

/// The answers of an application as a revision shows them: projected on its nodes, in the live
/// rows of its repetitions, and told hidden or shown by its conditions.
#[derive(Debug)]
pub struct Form {
    read_at: Timestamp,
    sequence: i32,
    values: HashMap<(NodeId, Option<RowId>), Shown>,
    /// What the fields were last filled in with, for those that were with something.
    filled: HashMap<(NodeId, Option<RowId>), Shown>,
    rows: HashMap<NodeId, Vec<RowId>>,
    /// Where each live row is among the others, which a row added or moved is placed against.
    positions: HashMap<RowId, String>,
    hidden: Hidden,
}

impl Answers {
    /// Main as it is now.
    pub async fn main(application: &Application) -> laravel::Result<Answers> {
        // Both are read ahead of the atoms, so a view is never older than it says.
        let read_at = laravel::now().into();
        let sequence = sequence_of(application).await?;
        let atoms = ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.eq(application.id))
            .filter(ApplicationAtom::since.is_not_null() & ApplicationAtom::until.is_null())
            .get()
            .await?;

        Ok(Answers::of(read_at, sequence, atoms))
    }

    /// Main as it is now for each of the applications, by their ids, with the atoms of the nodes
    /// only: their `Form` is right for what `AggregateSchema::needed_for` gave the nodes for, and
    /// for nothing else.
    pub async fn main_of_each(
        applications: &[Application],
        nodes: &HashSet<NodeId>,
    ) -> laravel::Result<HashMap<Uuid, Answers>> {
        let read_at = laravel::now().into();
        let ids: Vec<Uuid> = applications.iter().map(|application| application.id).collect();
        let sequences: HashMap<Uuid, i32> = db::table("application_changesets")
            .select(("application_id", col("sequence").max().alias("sequence")))
            .filter(col("application_id").is_in(&ids))
            .filter(col("sequence").is_not_null())
            .group_by(["application_id"])
            .get::<(Uuid, i32)>()
            .await?
            .into_iter()
            .collect();
        let atoms = ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.is_in(&ids))
            .filter(ApplicationAtom::node_id.is_in(nodes.iter()))
            .filter(ApplicationAtom::since.is_not_null() & ApplicationAtom::until.is_null())
            .get()
            .await?;

        let mut of_each: HashMap<Uuid, Vec<ApplicationAtom>> = ids.iter().map(|id| (*id, Vec::new())).collect();

        for atom in atoms {
            of_each.entry(atom.application_id).or_default().push(atom);
        }

        Ok(of_each
            .into_iter()
            .map(|(id, atoms)| {
                (
                    id,
                    Answers::of(read_at, sequences.get(&id).copied().unwrap_or(0), atoms),
                )
            })
            .collect())
    }

    /// Main as it was once the changeset of the sequence was merged.
    pub async fn as_of(application: &Application, sequence: i32) -> laravel::Result<Answers> {
        let read_at = laravel::now().into();
        let atoms = ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.eq(application.id))
            .filter(ApplicationAtom::since.le(sequence))
            .filter(ApplicationAtom::until.is_null() | ApplicationAtom::until.gt(sequence))
            .get()
            .await?;

        Ok(Answers::of(read_at, sequence, atoms))
    }

    /// Main as it is now, with the atoms of the open buffer in place of those of the same key: what
    /// the editor whose buffer it is is shown.
    pub async fn with_buffer(application: &Application, buffer: &ApplicationChangeset) -> laravel::Result<Answers> {
        let mut answers = Answers::main(application).await?;
        let written = buffer.written().await?;

        answers.atoms.extend(written.into_iter().map(|atom| (key(&atom), atom)));

        Ok(answers)
    }

    /// The sequence of main the view was read at: 0 before anything was merged.
    pub fn sequence(&self) -> i32 {
        self.sequence
    }

    /// The fields whose answer came to main after it was at the sequence, with their row for those
    /// in a repetition.
    pub fn changed_since(&self, sequence: i32) -> impl Iterator<Item = (&NodeId, Option<&RowId>)> {
        self.atoms
            .values()
            .filter(move |atom| atom.kind == AtomKind::Value && atom.since.is_some_and(|since| since > sequence))
            .map(|atom| (&atom.node_id, atom.row_id.as_ref()))
    }

    /// The answers as the schema shows them, or the aggregate of a form's schemas. An atom whose
    /// node it doesn't have is left out, and so are the values of a row that is deleted or that
    /// its repetition doesn't have. A boolean that was never answered, or was cleared, is false.
    pub fn on(&self, schema: &impl Layout) -> Form {
        let placed: HashMap<_, _> = schema
            .placed()
            .into_iter()
            .map(|place| (&place.node.id, place))
            .collect();

        let mut rows: HashMap<NodeId, Vec<(&str, RowId)>> = HashMap::new();

        for atom in self.atoms.values() {
            let (AtomData::Row(marker), Some(row)) = (&atom.data, &atom.row_id) else {
                continue;
            };
            let is_repetition = placed
                .get(&atom.node_id)
                .is_some_and(|place| place.node.attributes.kind == NodeKind::Repetition);

            if is_repetition && !marker.deleted {
                rows.entry(atom.node_id.clone())
                    .or_default()
                    .push((&marker.position, row.clone()));
            }
        }

        let positions: HashMap<RowId, String> = rows
            .values()
            .flatten()
            .map(|(position, row)| (row.clone(), (*position).to_owned()))
            .collect();
        let rows: HashMap<NodeId, Vec<RowId>> = rows
            .into_iter()
            .map(|(repetition, mut rows)| {
                rows.sort();

                (repetition, rows.into_iter().map(|(_, row)| row).collect())
            })
            .collect();
        let live: HashSet<(&NodeId, &RowId)> = rows
            .iter()
            .flat_map(|(repetition, rows)| rows.iter().map(move |row| (repetition, row)))
            .collect();

        let mut values = HashMap::new();
        let mut filled = HashMap::new();

        for atom in self.atoms.values() {
            let (AtomData::Value(answer), None) = (&atom.data, &atom.item_id) else {
                continue;
            };
            let Some(place) = placed.get(&atom.node_id) else {
                continue;
            };
            let reachable = match (place.repetition, &atom.row_id) {
                (None, None) => true,
                (Some(repetition), Some(row)) => live.contains(&(repetition, row)),
                _ => false,
            };

            if !reachable {
                continue;
            }

            let key = (atom.node_id.clone(), atom.row_id.clone());

            if let Some(shown) = atom.filled.as_ref().and_then(|filled| filled.shown_as(place.node)) {
                filled.insert(key.clone(), shown);
            }
            if let Some(shown) = answer.shown_as(place.node) {
                values.insert(key, shown);
            }
        }

        // A boolean is a switch, which is off until it is switched on.
        for place in placed.values() {
            if place.node.attributes.kind.node_type() != NodeType::Boolean {
                continue;
            }

            let in_rows: Vec<Option<RowId>> = match place.repetition {
                Some(repetition) => rows.get(repetition).into_iter().flatten().cloned().map(Some).collect(),
                None => vec![None],
            };

            for row in in_rows {
                values
                    .entry((place.node.id.clone(), row))
                    .or_insert(Shown::Boolean(false));
            }
        }

        let mut form = Form {
            read_at: self.read_at,
            sequence: self.sequence,
            values,
            filled,
            rows,
            positions,
            hidden: Hidden::default(),
        };
        form.hidden = schema.hidden(&form);

        form
    }

    fn of(read_at: Timestamp, sequence: i32, atoms: Vec<ApplicationAtom>) -> Answers {
        Answers {
            read_at,
            sequence,
            atoms: atoms.into_iter().map(|atom| (key(&atom), atom)).collect(),
        }
    }
}

impl Form {
    /// When the answers were read: they have every write saved before then, whoever made it.
    pub fn read_at(&self) -> Timestamp {
        self.read_at
    }

    /// The sequence of main the answers were read at.
    pub fn sequence(&self) -> i32 {
        self.sequence
    }

    /// What is answered to the field, in the row for a field in a repetition, whether the field
    /// is shown or not.
    pub fn value(&self, field: &NodeId, row: Option<&RowId>) -> Option<&Shown> {
        self.values.get(&(field.clone(), row.cloned()))
    }

    /// Every value, by its field and its row, whether the field is shown or not.
    pub fn values(&self) -> impl Iterator<Item = (&NodeId, Option<&RowId>, &Shown)> {
        self.values
            .iter()
            .map(|((field, row), shown)| (field, row.as_ref(), shown))
    }

    /// What each field was last filled in with, by its field and its row, whatever it is answered
    /// since: the field is customised when that is something else. None for one that was never
    /// filled in, or whose option had nothing for it.
    pub fn filled(&self) -> impl Iterator<Item = (&NodeId, Option<&RowId>, &Shown)> {
        self.filled
            .iter()
            .map(|((field, row), shown)| (field, row.as_ref(), shown))
    }

    /// The live rows of the repetition, in their order.
    pub fn rows(&self, repetition: &NodeId) -> &[RowId] {
        self.rows.get(repetition).map_or(&[], Vec::as_slice)
    }

    /// Where a live row is among the others of its repetition.
    pub fn position(&self, row: &RowId) -> Option<&str> {
        self.positions.get(row).map(String::as_str)
    }

    pub fn is_shown(&self, node: &NodeId, row: Option<&RowId>) -> bool {
        !self.hidden.contains(node, row)
    }

    /// Whether the answers meet the condition, which looks at the scope and is no node's. None meet
    /// one that can't be resolved.
    pub fn meets(&self, condition: &Condition, scope: &Scope<'_>) -> bool {
        condition.check(scope).is_ok_and(|condition| condition.holds(self))
    }

    /// What the answers hide.
    pub fn hidden(&self) -> &Hidden {
        &self.hidden
    }
}

impl Answered for Form {
    fn rows(&self, repetition: &NodeId) -> &[RowId] {
        Form::rows(self, repetition)
    }

    fn value(&self, field: &NodeId, row: Option<&RowId>) -> Option<Value> {
        Form::value(self, field, row).map(Value::from)
    }
}

/// The answers as a condition that is no node's sees them: to the fields that are filled in once,
/// for those that are shown.
impl Values for Form {
    fn value(&self, column: &Column) -> Option<Value> {
        let Column::Node(field) = column;

        self.is_shown(field, None)
            .then(|| Form::value(self, field, None).map(Value::from))
            .flatten()
    }
}

/// The sequence main is at: that of the last changeset merged, or 0.
async fn sequence_of(application: &Application) -> laravel::Result<i32> {
    let sequence: Option<i32> = ApplicationChangeset::query()
        .filter(ApplicationChangeset::application_id.eq(application.id))
        .max(ApplicationChangeset::sequence)
        .await?;

    Ok(sequence.unwrap_or(0))
}

fn key(atom: &ApplicationAtom) -> Key {
    (atom.node_id.clone(), atom.row_id.clone(), atom.item_id.clone())
}
