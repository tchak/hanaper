//! What an editor changed over main, what keeps it from being merged, and the merge itself: see
//! "Merging" in design/atoms.md.

use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::lang;
use laravel::model::{IntoRow, row, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::Serialize;

use super::changeset::{is_filled_as_main, says_what_main_says};
use super::{
    Answer, Answers, ApplicationAtom, ApplicationChangeset, AtomData, ChangesetKind, Form, Key, RowMarker, Shown,
    validation,
};
use crate::models::schema::{Audience, NodeId, NodeKind, Placed};
use crate::models::{
    Application, HandoverCause, Repository, RepositoryRevision, Routed, RowId, Schema, User, UserAgent,
};

/// What main has by now that isn't what the editor was shown when they wrote over it. Their
/// buffer isn't merged until they have settled each: the last writer never wins silently.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Conflict {
    /// The answer to a field the editor changed was changed on main.
    Answer { field: NodeId, row: Option<RowId> },
    /// A row the editor moved was moved on main.
    RowMoved { repetition: NodeId, row: RowId },
    /// A row the editor changed was deleted on main. It comes with where it goes and what it holds
    /// once it is restored, by the field.
    RowDeleted {
        repetition: NodeId,
        row: RowId,
        position: String,
        values: BTreeMap<NodeId, Shown>,
    },
    /// A row the editor deleted was changed on main.
    RowChanged { repetition: NodeId, row: RowId },
}

/// What became of a merge that was not refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merge {
    Merged,
    /// The buffer changed nothing of main, so it was discarded: it leaves nothing in the history.
    Unchanged,
    /// The buffer is left as it is, for its editor to settle its conflicts.
    InConflict,
}

/// Main as it is now, with what an editor wrote in their buffer over it, on the revision the
/// application answers.
pub struct Overlay<'a> {
    pub(super) schema: &'a Schema,
    /// Whom the fields the buffer is written to are for.
    audience: Audience,
    pub(super) main: Answers,
    pub(super) buffer: HashMap<Key, ApplicationAtom>,
    /// What the read-only fields are answered, where main has something else: see `fill_in_read_only`.
    pub(super) read_only: Vec<ApplicationAtom>,
    /// What they would be, were the choices that the answers hide shown.
    pub(super) withheld: Vec<ApplicationAtom>,
}

impl<'a> Overlay<'a> {
    pub async fn of(
        application: &Application,
        changeset: &ApplicationChangeset,
        schema: &'a Schema,
    ) -> laravel::Result<Overlay<'a>> {
        let mut overlay = Overlay {
            schema,
            audience: changeset.kind.audience(),
            main: Answers::main(application).await?,
            buffer: HashMap::new(),
            read_only: Vec::new(),
            withheld: Vec::new(),
        };
        let written = changeset.written().await?;
        // What was written to a node that the form no longer has, keeps to others by now or made
        // read-only isn't merged: nothing goes by it either.
        let nodes: HashSet<NodeId> = overlay
            .placed()
            .iter()
            .filter(|place| !place.node.attributes.read_only)
            .map(|place| place.node.id.clone())
            .collect();

        overlay.buffer = written
            .into_iter()
            .filter(|atom| nodes.contains(&atom.node_id))
            .map(|atom| (super::key(&atom), atom))
            .collect();

        // What a reviewer answers the fields for them only with changes nothing of those for everyone.
        if overlay.audience == Audience::Everyone {
            overlay.fill_in_read_only().await?;
        }

        Ok(overlay)
    }

    /// Main alone.
    pub fn main(&self) -> Form {
        self.main.on(self.schema)
    }

    /// What the editor is shown.
    pub fn form(&self) -> Form {
        self.answers().on(self.schema)
    }

    /// As `form`, before the schema shows them.
    pub fn answers(&self) -> Answers {
        self.with([])
    }

    /// As `answers`, for the page that changes them: it also has what a choice that is hidden would
    /// fill the read-only fields in with, and leaves it out itself for as long as the choice is.
    pub fn answers_to_edit(&self) -> Answers {
        self.with(self.withheld.iter().cloned())
    }

    /// What main would be once the buffer is merged: what the editor is shown, with what the merge
    /// fills in for the reviewers only.
    pub async fn merged(&self) -> laravel::Result<Form> {
        let fills = self.fills(&self.kept(&self.form())).await?;

        Ok(self.with(fills).on(self.schema))
    }

    /// The conflicts of the buffer, in the order of the schema. What the merge drops is in none:
    /// what says what main says, what is hidden, and what a row the buffer deletes holds.
    pub fn conflicts(&self) -> Vec<Conflict> {
        let form = self.form();
        let mut conflicts = Vec::new();

        for place in self.placed() {
            let mut atoms: Vec<_> = self
                .buffer
                .values()
                .filter(|atom| atom.node_id == place.node.id && !self.is_as_on_main(atom, &place))
                .collect();
            atoms.sort_by(|one, other| one.row_id.cmp(&other.row_id));

            for atom in atoms {
                // Each answer written in a row that main deleted would tell of the same conflict.
                let is_told = conflicts.iter().any(
                    |conflict| matches!(conflict, Conflict::RowDeleted { row, .. } if Some(row) == atom.row_id.as_ref()),
                );
                if is_told {
                    continue;
                }

                let conflict = match (&atom.data, &atom.row_id) {
                    (AtomData::Row(marker), Some(row)) if form.is_shown(&atom.node_id, None) => {
                        self.conflict_of_row(atom, marker, row)
                    }
                    (AtomData::Value(_), row) => self.conflict_of_answer(atom, &place, row.as_ref(), &form),
                    _ => None,
                };

                conflicts.extend(conflict);
            }
        }

        conflicts
    }

    fn conflict_of_row(&self, atom: &ApplicationAtom, marker: &RowMarker, row: &RowId) -> Option<Conflict> {
        let on_main = self.main.atoms.get(&super::key(atom))?;
        let is_replaced = atom.replaces_id != Some(on_main.id);
        let repetition = atom.node_id.clone();

        if marker.deleted {
            // What was changed of the fields for another audience doesn't count: the editor isn't
            // shown them.
            let shown: HashSet<&NodeId> = self.placed().into_iter().map(|place| &place.node.id).collect();
            let changed_since = |other: &ApplicationAtom| {
                other.row_id.as_ref() == Some(row)
                    && other.since.is_some_and(|since| since > atom.base)
                    && shown.contains(&other.node_id)
            };

            return (is_replaced || self.main.atoms.values().any(changed_since)).then(|| Conflict::RowChanged {
                repetition,
                row: row.clone(),
            });
        }

        match &on_main.data {
            AtomData::Row(on_main) if is_replaced && on_main.deleted => Some(self.row_deleted(repetition, row)),
            _ => is_replaced.then(|| Conflict::RowMoved {
                repetition,
                row: row.clone(),
            }),
        }
    }

    fn conflict_of_answer(
        &self,
        atom: &ApplicationAtom,
        place: &Placed,
        row: Option<&RowId>,
        form: &Form,
    ) -> Option<Conflict> {
        if let (Some(repetition), Some(row)) = (place.repetition, row) {
            if !form.is_shown(repetition, None) {
                return None;
            }
            if self.is_deleted_on_main_only(repetition, row) {
                return Some(self.row_deleted(repetition.clone(), row));
            }
            if !form.rows(repetition).contains(row) {
                return None;
            }
        }

        let on_main = self.main.atoms.get(&super::key(atom)).map(|on_main| on_main.id);

        (form.is_shown(&atom.node_id, row) && on_main != atom.replaces_id).then(|| Conflict::Answer {
            field: atom.node_id.clone(),
            row: row.cloned(),
        })
    }

    /// Whether main deleted the row, and the buffer neither restored nor deleted it since.
    fn is_deleted_on_main_only(&self, repetition: &NodeId, row: &RowId) -> bool {
        let key = (repetition.clone(), Some(row.clone()), None);
        let on_main = self.main.atoms.get(&key);
        let is_deleted = |atom: &ApplicationAtom| matches!(&atom.data, AtomData::Row(marker) if marker.deleted);

        on_main.is_some_and(is_deleted)
            && self
                .buffer
                .get(&key)
                .is_none_or(|marker| !is_deleted(marker) && marker.replaces_id != on_main.map(|on_main| on_main.id))
    }

    fn row_deleted(&self, repetition: NodeId, row: &RowId) -> Conflict {
        let key = (repetition.clone(), Some(row.clone()), None);
        let restored = self
            .buffer
            .get(&key)
            .or(self.main.atoms.get(&key))
            .cloned()
            .map(|mut atom| {
                if let AtomData::Row(marker) = &mut atom.data {
                    marker.deleted = false;
                }

                atom
            });
        let form = self.with(restored).on(self.schema);
        let written: HashSet<&NodeId> = self.placed().into_iter().map(|place| &place.node.id).collect();
        let values = form
            .values()
            .filter(|(field, of, _)| *of == Some(row) && written.contains(field) && form.is_shown(field, *of))
            .map(|(field, _, shown)| (field.clone(), shown.clone()))
            .collect();

        Conflict::RowDeleted {
            position: form.position(row).unwrap_or_default().to_owned(),
            repetition,
            row: row.clone(),
            values,
        }
    }

    /// The atoms of the buffer that a merge brings to main. Left out are those that say what main
    /// says; those of nodes the form no longer has, which their editor can't see; those that the
    /// result hides; and what is in a row that is deleted, with the row itself when main never
    /// had it.
    pub(super) fn kept(&self, form: &Form) -> Vec<&ApplicationAtom> {
        let placed: HashMap<_, _> = self.placed().into_iter().map(|place| (&place.node.id, place)).collect();

        self.buffer
            .values()
            .filter(|atom| {
                let Some(place) = placed.get(&atom.node_id) else {
                    return false;
                };
                let is_reachable = match (&atom.data, place.repetition, &atom.row_id) {
                    (AtomData::Row(marker), _, _) => {
                        form.is_shown(&atom.node_id, None)
                            && (!marker.deleted || self.main.atoms.contains_key(&super::key(atom)))
                    }
                    (AtomData::Value(_), Some(repetition), Some(row)) => {
                        form.rows(repetition).contains(row) && form.is_shown(&atom.node_id, Some(row))
                    }
                    (AtomData::Value(_), _, row) => form.is_shown(&atom.node_id, row.as_ref()),
                };

                is_reachable && !self.is_as_on_main(atom, place)
            })
            .collect()
    }

    /// What clears the answers and the rows of main that were shown and that the result hides,
    /// whoever they are for: each with the atom of main it takes the place of. What was hidden
    /// already is left as it is: a publication hid it, not the merge.
    async fn cleared(&self, form: &Form) -> laravel::Result<Vec<(&ApplicationAtom, AtomData)>> {
        let before = self.main();
        let is_newly_hidden =
            |node: &NodeId, row: Option<&RowId>| before.is_shown(node, row) && !form.is_shown(node, row);
        let mut cleared = Vec::new();

        for place in self.schema.placed() {
            let id = &place.node.id;

            if place.node.attributes.kind == NodeKind::Repetition {
                for row in before.rows(id).iter().filter(|_| is_newly_hidden(id, None)) {
                    let on_main = &self.main.atoms[&(id.clone(), Some(row.clone()), None)];
                    let AtomData::Row(marker) = &on_main.data else {
                        continue;
                    };

                    cleared.push((
                        on_main,
                        AtomData::Row(RowMarker {
                            deleted: true,
                            ..marker.clone()
                        }),
                    ));
                }
                continue;
            }
            if !place.node.attributes.kind.is_field() {
                continue;
            }

            let rows: Vec<Option<&RowId>> = match place.repetition {
                // Its rows are deleted whole, and what they hold is out of reach with them.
                Some(repetition) if !form.is_shown(repetition, None) => Vec::new(),
                Some(repetition) => form
                    .rows(repetition)
                    .iter()
                    .filter(|row| before.rows(repetition).contains(row))
                    .map(Some)
                    .collect(),
                None => vec![None],
            };

            for row in rows.into_iter().filter(|row| is_newly_hidden(id, *row)) {
                let Some(on_main) = self.main.atoms.get(&(id.clone(), row.cloned(), None)) else {
                    continue;
                };
                let nothing = AtomData::Value(Answer::sent(place.node, None).await?);

                if !says_what_main_says(&nothing, Some(&on_main.data), place.node) {
                    cleared.push((on_main, nothing));
                }
            }
        }

        Ok(cleared)
    }

    pub(super) fn is_as_on_main(&self, atom: &ApplicationAtom, place: &Placed) -> bool {
        let on_main = self.main.atoms.get(&super::key(atom));

        says_what_main_says(&atom.data, on_main.map(|on_main| &on_main.data), place.node)
            && is_filled_as_main(
                atom.filling().as_ref(),
                on_main.and_then(ApplicationAtom::filling).as_ref(),
                place.node,
            )
    }

    /// The buffer over main, with the read-only fields as it has them, and the atoms over both.
    pub(super) fn with(&self, atoms: impl IntoIterator<Item = ApplicationAtom>) -> Answers {
        let mut answers = self.main.clone();

        answers
            .atoms
            .extend(self.buffer.iter().map(|(key, atom)| (key.clone(), atom.clone())));
        answers
            .atoms
            .extend(self.read_only.iter().map(|atom| (super::key(atom), atom.clone())));
        answers
            .atoms
            .extend(atoms.into_iter().map(|atom| (super::key(&atom), atom)));

        answers
    }

    /// The nodes the buffer is written to.
    fn placed(&self) -> Vec<Placed<'_>> {
        let mut placed = self.schema.placed();
        placed.retain(|place| place.node.attributes.audience == self.audience);

        placed
    }
}

impl ApplicationChangeset {
    /// Merges the correction or the review the editor has open, as the next sequence of the
    /// application. A correction has the whole form held to what the revision the application
    /// answers by then asks for, whatever it changes of it. A review only has what it changes held
    /// to it, and may leave blank what has to be answered.
    pub async fn merge(
        application: &Application,
        kind: ChangesetKind,
        author: &User,
        user_agent: &UserAgent,
    ) -> laravel::Result<Merge> {
        db::transaction(async |_| {
            // Taken ahead of the application, as a publication takes them, which then waits for
            // the merges under way.
            let repository = Repository::query()
                .has_where(
                    Repository::revisions,
                    RepositoryRevision::id.eq(application.repository_revision_id),
                )
                .shared_lock()
                .first_or_fail()
                .await?;
            let mut application = Application::query()
                .filter(Application::id.eq(application.id))
                .lock_for_update()
                .first_or_fail()
                .await?;
            kind.check_taken_by(&application)?;

            let Some(changeset) = ApplicationChangeset::open_of(&application, kind, author).await? else {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("These changes were merged or discarded."),
                ));
            };
            let schema = application.schema().await?;
            let overlay = Overlay::of(&application, &changeset, &schema).await?;

            if !overlay.conflicts().is_empty() {
                return Ok(Merge::InConflict);
            }

            let form = overlay.form();
            let kept = overlay.kept(&form);

            if kept.is_empty() && overlay.shown_read_only(&form).is_empty() {
                changeset.delete().await?;

                return Ok(Merge::Unchanged);
            }

            match kind {
                ChangesetKind::Review => {
                    let changed = kept.iter().map(|atom| (&atom.node_id, atom.row_id.as_ref())).collect();

                    validation::check_review(&schema, &form, &changed, Schema::latest_now())?;
                }
                _ => validation::check(&schema, &form, Schema::latest_now())?,
            }
            check_rows(&schema, &form)?;

            let merged_at: Timestamp = laravel::now().into();

            // Only what its owners send takes an application to another team: a reviewer doesn't lose
            // it by correcting it. One that a reviewer moved stays where it was moved.
            if kind == ChangesetKind::OwnerCorrection
                && application.routed == Routed::Automatically
                && let Some(team) = repository.route(&application, &schema, &form).await?
                && application.team_id != Some(team)
            {
                application
                    .hand_over(
                        team,
                        HandoverCause::Correction,
                        Some(changeset.id),
                        author,
                        user_agent,
                        merged_at,
                    )
                    .await?;
            }

            changeset
                .merge_atoms(&application, author, user_agent, merged_at, &overlay, kept)
                .await?;

            Ok(Merge::Merged)
        })
        .await
    }

    /// Merges the draft as the first sequence of the application, in the transaction that submits
    /// it, with the application locked: `application` is as it is once locked, on the revision it
    /// answers by then. The fields for everyone are held to what the revision asks of them, and
    /// what the draft wrote that the revision doesn't ask its owners, or that the result hides, is
    /// not merged. The owner who submits becomes its author. A draft is merged even when it is
    /// empty: sequence 1 is the application as it was submitted. `application` is given the team
    /// its answers send it to, for whoever submits it to save.
    pub async fn merge_draft(
        self,
        application: &mut Application,
        repository: &Repository,
        author: &User,
        user_agent: &UserAgent,
        merged_at: Timestamp,
    ) -> laravel::Result<()> {
        let schema = application.schema().await?;
        let overlay = Overlay::of(application, &self, &schema).await?;
        let form = overlay.form();

        validation::check(&schema, &form, Schema::latest_now())?;

        let kept = overlay.kept(&form);

        application.team_id = repository.route(application, &schema, &form).await?;
        application
            .record_handover(
                None,
                HandoverCause::Submission,
                Some(self.id),
                author,
                user_agent,
                merged_at,
            )
            .await?;

        self.merge_atoms(application, author, user_agent, merged_at, &overlay, kept)
            .await
    }

    /// Puts what is kept of the buffer on main, with what the read-only fields are answered, what it
    /// fills in for the reviewers only and what clears what the result hides.
    async fn merge_atoms(
        mut self,
        application: &Application,
        author: &User,
        user_agent: &UserAgent,
        merged_at: Timestamp,
        overlay: &Overlay<'_>,
        kept: Vec<&ApplicationAtom>,
    ) -> laravel::Result<()> {
        let sequence = overlay.main.sequence + 1;
        let fills = overlay.fills(&kept).await?;
        let form = overlay.with(fills.iter().cloned()).on(overlay.schema);
        let fills: Vec<ApplicationAtom> = overlay
            .shown_read_only(&form)
            .into_iter()
            .cloned()
            .chain(fills)
            .collect();
        let mut replaced: Vec<Uuid> = kept
            .iter()
            .copied()
            .chain(&fills)
            .filter_map(|atom| atom.replaces_id)
            .collect();

        // What is dropped goes first: what clears a field may take its key.
        self.atoms()
            .filter(ApplicationAtom::id.is_not_in(kept.iter().map(|atom| atom.id)))
            .delete()
            .await?;

        // An atom that wasn't filled in here is merged with what filled in the one it replaces. What
        // clears a field isn't: picking the option again is to fill it in.
        db::query!(
            "UPDATE application_atoms AS written SET filled = replaced.filled, filled_from = replaced.filled_from \
             FROM application_atoms AS replaced \
             WHERE written.changeset_id = {self.id} AND written.filled_from IS NULL \
               AND replaced.id = written.replaces_id AND replaced.filled_from IS NOT NULL"
        )
        .update()
        .await?;

        let filling: Vec<_> = fills
            .into_iter()
            .map(|fill| {
                row!(ApplicationAtom {
                    application_id: application.id,
                    changeset_id: self.id,
                    written_by_id: author.id,
                    node_id: fill.node_id,
                    row_id: fill.row_id,
                    kind: fill.data.kind(),
                    data: fill.data,
                    filled: fill.filled,
                    filled_from: fill.filled_from,
                    base: fill.base,
                    replaces_id: fill.replaces_id,
                })
            })
            .collect();

        insert_atoms(filling).await?;

        let cleared = overlay.cleared(&form).await?;
        replaced.extend(cleared.iter().map(|(on_main, _)| on_main.id));
        let clearing: Vec<_> = cleared
            .into_iter()
            .map(|(on_main, data)| {
                row!(ApplicationAtom {
                    application_id: application.id,
                    changeset_id: self.id,
                    written_by_id: author.id,
                    node_id: on_main.node_id.clone(),
                    row_id: on_main.row_id.clone(),
                    kind: data.kind(),
                    data,
                    base: overlay.main.sequence,
                    replaces_id: on_main.id,
                })
            })
            .collect();

        insert_atoms(clearing).await?;

        // In this order: main has one live atom per key at every statement.
        ApplicationAtom::query()
            .filter(ApplicationAtom::id.is_in(replaced))
            .update()
            .until(sequence)
            .await?;
        self.atoms().update().since(sequence).lid(None::<Uuid>).await?;
        update!(self {
            author,
            sequence,
            repository_revision_id: application.repository_revision_id,
            merged_at,
            user_agent: user_agent.as_str(),
        })
        .await
    }
}

/// Inserts the atoms a merge adds, so many at a time: a statement only binds so many values, and a
/// merge may clear more answers than one takes.
async fn insert_atoms<R: IntoRow<ApplicationAtom>>(mut rows: Vec<R>) -> laravel::Result<()> {
    const AT_A_TIME: usize = 1_000;

    while !rows.is_empty() {
        let next = rows.len().min(AT_A_TIME);

        ApplicationAtom::insert(rows.drain(..next)).await?;
    }

    Ok(())
}

/// Refuses a repetition that holds too many rows, which adding one doesn't always tell: each of two
/// buffers may add the last.
fn check_rows(schema: &Schema, form: &Form) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    for place in schema.placed() {
        if form.rows(&place.node.id).len() > NodeKind::MAX_ROWS {
            errors.add(
                place.node.id.to_string(),
                lang::get!("A repetition holds :max rows at most.", max = NodeKind::MAX_ROWS),
            );
        }
    }

    match errors.is_empty() {
        true => Ok(()),
        false => Err(errors.into()),
    }
}
