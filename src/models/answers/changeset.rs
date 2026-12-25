use std::collections::{HashMap, HashSet};

use laravel::db::{self, Condition};
use laravel::lang;
use laravel::model::{BelongsTo, create, model, row, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    Answer, Answers, ApplicationAtom, AtomData, AtomKind, FieldKey, FilledFields, Filling, Form, RowMarker, RowRef,
    sequence_of, validation,
};
use crate::models::schema::{Audience, Node, NodeId, NodeKind, NodeType, Placed, condition};
use crate::models::{Application, ApplicationState, RepositoryRevision, RowId, Schema, User, UserAgent};

/// The flow a changeset is part of, which tells what its merge validates and what it is in the
/// history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ChangesetKind {
    /// The form, which the owners fill in together until it is submitted.
    Draft,
    /// An owner's corrections to the fields for everyone, once the form is submitted.
    OwnerCorrection,
    /// A reviewer's corrections to the fields for everyone, once the form is submitted.
    ReviewerCorrection,
    /// A reviewer's changes to the fields for the reviewers only.
    Review,
}

impl ChangesetKind {
    /// The corrections, whoever makes them.
    pub const CORRECTIONS: [ChangesetKind; 2] = [ChangesetKind::OwnerCorrection, ChangesetKind::ReviewerCorrection];

    /// What a member of the team the application was submitted to has open as one.
    pub const OF_REVIEWERS: [ChangesetKind; 2] = [ChangesetKind::ReviewerCorrection, ChangesetKind::Review];

    /// Whom the fields it is written to are for. It holds no answer to any other but those its
    /// merge adds.
    pub fn audience(self) -> Audience {
        match self {
            ChangesetKind::Draft | ChangesetKind::OwnerCorrection | ChangesetKind::ReviewerCorrection => {
                Audience::Everyone
            }
            ChangesetKind::Review => Audience::Reviewers,
        }
    }

    /// Whether the application can be written to so in the state it is in.
    pub fn is_taken_by(self, application: &Application) -> bool {
        match self {
            ChangesetKind::Draft => application.can_be_submitted(),
            ChangesetKind::OwnerCorrection | ChangesetKind::ReviewerCorrection => application.can_be_corrected(),
            ChangesetKind::Review => application.submitted_at.is_some(),
        }
    }

    /// Refuses what the application doesn't take in the state it is in.
    pub(super) fn check_taken_by(self, application: &Application) -> laravel::Result<()> {
        match self.is_taken_by(application) {
            true => Ok(()),
            false => Err(laravel::abort_with(
                409,
                lang::get!("This can't be changed in the state the application is in."),
            )),
        }
    }
}

/// What an editor writes to an application, a field at a time. While it is open it is their
/// buffer, which only holds what they changed. Merged, it is put on main, takes the next
/// sequence of the application, and stays as the record of the merge.
#[model]
pub struct ApplicationChangeset {
    pub id: Uuid,
    pub application_id: Uuid,
    /// Whose it is, and who merged it. The draft has none until it is submitted.
    pub author_id: Option<Uuid>,
    pub kind: ChangesetKind,
    /// 1, 2, 3… in the order the changesets of the application were merged. None while it is open.
    pub sequence: Option<i32>,
    /// The revision the application answered when the changeset was merged.
    pub repository_revision_id: Option<Uuid>,
    pub merged_at: Option<Timestamp>,
    /// Where the changeset was merged from, as `ApplicationTransition` keeps it.
    pub user_agent: Option<String>,
    pub created_at: Timestamp,
    /// When it was last written to, even if only to take something back: see `retention`.
    pub updated_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub author: BelongsTo<Option<User>>,
    #[belongs_to]
    pub repository_revision: BelongsTo<Option<RepositoryRevision>>,
}

impl ApplicationChangeset {
    /// Opens the draft of an application that is just started, which its owners write to
    /// together until it is submitted.
    pub async fn open_draft(application: &Application) -> laravel::Result<ApplicationChangeset> {
        create!(ApplicationChangeset {
            application,
            kind: ChangesetKind::Draft,
        })
        .await
    }

    /// The draft of the application, for as long as it is one.
    pub async fn draft_of(application: &Application) -> laravel::Result<ApplicationChangeset> {
        match ApplicationChangeset::open_draft_of(application).await? {
            Some(draft) if application.state == ApplicationState::Draft => Ok(draft),
            _ => Err(laravel::abort_with(
                409,
                lang::get!("This application is no longer a draft."),
            )),
        }
    }

    /// The draft of the application while it is yet to be merged, whatever state the application is in.
    pub async fn open_draft_of(application: &Application) -> laravel::Result<Option<ApplicationChangeset>> {
        ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(application.id))
            .filter(ApplicationChangeset::kind.eq(ChangesetKind::Draft))
            .filter(ApplicationChangeset::sequence.is_null())
            .first()
            .await
    }

    /// What the editor writes to: what they have open of the kind, for as long as the application
    /// takes it, or the draft in place of an owner's correction until the application is submitted.
    pub async fn open_to(
        application: &Application,
        kind: ChangesetKind,
        editor: &User,
    ) -> laravel::Result<Option<ApplicationChangeset>> {
        match (application.state, kind) {
            (ApplicationState::Draft, ChangesetKind::OwnerCorrection) => {
                ApplicationChangeset::open_draft_of(application).await
            }
            _ if kind.is_taken_by(application) => ApplicationChangeset::open_of(application, kind, editor).await,
            _ => Ok(None),
        }
    }

    /// Opens a correction or a review of the editor's to an application that is submitted, or
    /// gives back the one of the kind they have open. Someone who is both an owner and a reviewer
    /// has one correction open at a time, as the one or the other.
    pub async fn open(
        application: &Application,
        kind: ChangesetKind,
        editor: &User,
    ) -> laravel::Result<ApplicationChangeset> {
        let is_reviewers = ChangesetKind::OF_REVIEWERS.contains(&kind);

        db::transaction(async |_| {
            if is_reviewers {
                // The removal of a member waits here, and is waited for: it discards what they have
                // open as a reviewer. The team is locked before the application, as it does.
                application.team().shared_lock().first_or_fail().await?;
            }

            // The start of a review waits here, and is waited for: it discards the corrections. So
            // is the removal of an owner, which discards theirs.
            let application = Application::query()
                .filter(Application::id.eq(application.id))
                .lock_for_update()
                .first_or_fail()
                .await?;
            kind.check_taken_by(&application)?;

            let has_role = match is_reviewers {
                true => application.is_reviewed_by(editor).await?,
                false => application.is_owned_by(editor).await?,
            };
            if !has_role {
                return Err(laravel::abort(404));
            }
            if let Some(open) = ApplicationChangeset::open_of(&application, kind, editor).await? {
                return Ok(open);
            }
            if ChangesetKind::CORRECTIONS.contains(&kind) {
                refuse_second_correction(&application, editor).await?;
            }

            create!(ApplicationChangeset {
                application: &application,
                author: editor,
                kind,
            })
            .await
        })
        .await
    }

    /// What the editor has open of the kind.
    pub async fn open_of(
        application: &Application,
        kind: ChangesetKind,
        editor: &User,
    ) -> laravel::Result<Option<ApplicationChangeset>> {
        ApplicationChangeset::all_open(&[kind])
            .filter(ApplicationChangeset::application_id.eq(application.id))
            .filter(ApplicationChangeset::author_id.eq(editor.id))
            .first()
            .await
    }

    /// The changesets of the kinds that are open, of every application. Deleting one discards it
    /// with what was written in it. It is for whoever holds its application locked: a write under
    /// way would otherwise be lost without its editor being told.
    pub fn all_open(kinds: &[ChangesetKind]) -> db::Builder<ApplicationChangeset> {
        ApplicationChangeset::query()
            .filter(ApplicationChangeset::kind.is_in(kinds.iter().copied()))
            .filter(ApplicationChangeset::sequence.is_null())
    }

    /// Discards what the editor has open of the kind, if anything.
    pub async fn discard(application: &Application, kind: ChangesetKind, editor: &User) -> laravel::Result<()> {
        db::transaction(async |_| {
            let application = Application::query()
                .filter(Application::id.eq(application.id))
                .lock_for_update()
                .first_or_fail()
                .await?;

            ApplicationChangeset::all_open(&[kind])
                .filter(ApplicationChangeset::application_id.eq(application.id))
                .filter(ApplicationChangeset::author_id.eq(editor.id))
                .delete()
                .await?;

            Ok(())
        })
        .await
    }

    pub fn is_open(&self) -> bool {
        self.sequence.is_none()
    }

    /// Merges the draft as the first sequence of the application, in the transaction that submits
    /// it, with the application locked: `application` is as it is once locked, on the revision it
    /// answers by then. The fields for everyone are held to what the revision asks of them, and
    /// what the draft wrote that the revision doesn't ask its owners, or that the result hides, is
    /// not merged. The owner who submits becomes
    /// its author. A draft is merged even when it is empty: sequence 1 is the application as it
    /// was submitted.
    pub async fn merge_draft(
        &mut self,
        application: &Application,
        author: &User,
        user_agent: &UserAgent,
        merged_at: Timestamp,
    ) -> laravel::Result<()> {
        let schema = application.schema().await?;
        let form = Answers::with_buffer(application, self).await?.on(&schema);

        validation::check(&schema, &form, Schema::latest_now())?;
        self.clear_unasked(&schema, &form).await?;

        let sequence = sequence_of(application).await? + 1;

        self.atoms().update().since(sequence).lid(None::<Uuid>).await?;
        update!(self {
            author,
            sequence,
            repository_revision_id: application.repository_revision_id,
            merged_at,
            user_agent: user_agent.as_str(),
        })
        .await?;

        Ok(())
    }

    /// Deletes what the draft wrote to the nodes the schema no longer has or keeps to the reviewers
    /// by now, what it wrote that the form hides, which goes by the atoms rather than by what the
    /// form shows of the live rows, and the rows the draft deleted with what was written
    /// in them. Every row of the draft was added by it, so a deleted one was never on main, and
    /// restoring it later would bring back what was thrown away.
    async fn clear_unasked(&self, schema: &Schema, form: &Form) -> laravel::Result<()> {
        let atoms = self.atoms().get().await?;
        let asked: HashSet<&NodeId> = schema
            .placed()
            .into_iter()
            .filter(|place| place.node.attributes.audience == self.kind.audience())
            .map(|place| &place.node.id)
            .collect();
        let deleted_rows: HashSet<&RowId> = atoms
            .iter()
            .filter_map(|atom| match (&atom.data, &atom.row_id) {
                (AtomData::Row(marker), Some(row)) if marker.deleted => Some(row),
                _ => None,
            })
            .collect();

        let cleared: Vec<Uuid> = atoms
            .iter()
            .filter(|atom| {
                let row = match atom.data {
                    // A repetition is outside its own rows.
                    AtomData::Row(_) => None,
                    AtomData::Value(_) => atom.row_id.as_ref(),
                };
                let is_in_deleted_row = atom.row_id.as_ref().is_some_and(|row| deleted_rows.contains(row));

                !asked.contains(&atom.node_id) || is_in_deleted_row || !form.is_shown(&atom.node_id, row)
            })
            .map(|atom| atom.id)
            .collect();

        if !cleared.is_empty() {
            ApplicationAtom::query()
                .filter(ApplicationAtom::id.is_in(cleared))
                .delete()
                .await?;
        }

        Ok(())
    }

    /// Writes what the editor sent for a field to the buffer, read as `Answer::sent` reads it.
    /// `sequence` is that of main as the editor was shown it: what they write is held to what
    /// they saw when it is merged. Picking an option of a choice fills in the fields it does, which
    /// are told as they are by then.
    pub async fn write_answer(
        &self,
        writer: &User,
        field: &FieldKey,
        sent: Option<Value>,
        sequence: i32,
    ) -> laravel::Result<FilledFields> {
        db::transaction(async |_| {
            let application = self.locked_application().await?;
            let schema = self.writable_schema(&application, sequence).await?;
            // A node that is no field is refused by `Answer::sent`.
            let Some(place) = placed(&schema, &field.node, self.kind.audience()) else {
                return Err(laravel::abort_with(410, lang::get!("The form has no such field.")));
            };

            let row = match (place.repetition, &field.row) {
                (None, None) => None,
                (Some(repetition), Some(row)) => Some(self.row_of(repetition, row).await?),
                _ => return Err(laravel::abort_with(410, lang::get!("The form has no such field."))),
            };
            let answer = Answer::sent(place.node, sent).await?;
            let picked = self.newly_picked(place.node, &answer, row.as_ref(), sequence).await?;

            self.put(
                writer,
                place.node,
                row.as_ref(),
                AtomData::Value(answer),
                None,
                sequence,
            )
            .await?;
            if let Some(option) = picked {
                self.fill_in(writer, &schema, place.node, &option, row.as_ref(), sequence)
                    .await?;
            }
            self.touch().await?;

            self.filled_by(&schema, place.node, row.as_ref()).await
        })
        .await
    }

    /// Adds a row to the repetition, at the position, and tells the id it is given. The client
    /// names it by the lid it made for it, so sending it again only tells the id again.
    pub async fn add_row(
        &self,
        writer: &User,
        repetition: &NodeId,
        lid: Uuid,
        position: String,
        sequence: i32,
    ) -> laravel::Result<RowId> {
        check_position(&position)?;

        db::transaction(async |_| {
            let mut application = self.locked_application().await?;
            let schema = self.writable_schema(&application, sequence).await?;

            if let Some(added) = self.atoms().filter(ApplicationAtom::lid.eq(lid)).first().await? {
                return Ok(added.row_id.expect("a marker names its row"));
            }

            let is_repetition = placed(&schema, repetition, self.kind.audience())
                .is_some_and(|place| place.node.attributes.kind == NodeKind::Repetition);
            if !is_repetition {
                return Err(laravel::abort_with(410, lang::get!("The form has no such repetition.")));
            }
            if self.live_rows(repetition).await? >= NodeKind::MAX_ROWS {
                invalid!(repetition => lang::get!("A repetition holds :max rows at most.", max = NodeKind::MAX_ROWS));
            }
            if self.added_rows(repetition).await? >= NodeKind::MAX_ADDED_ROWS {
                invalid!(repetition => lang::get!(
                    "No more rows can be added here: :max were already, those deleted since included.",
                    max = NodeKind::MAX_ADDED_ROWS,
                ));
            }

            let id = u64::try_from(application.next_id)
                .ok()
                .and_then(RowId::nth)
                .ok_or_else(|| laravel::abort_with(409, lang::get!("This application has no more rows to give.")))?;
            update!(application {
                next_id: application.next_id + 1
            })
            .await?;

            create!(ApplicationAtom {
                application_id: self.application_id,
                changeset_id: self.id,
                written_by_id: writer.id,
                node_id: repetition.clone(),
                row_id: id.clone(),
                kind: AtomKind::Row,
                data: AtomData::Row(RowMarker {
                    position,
                    deleted: false,
                }),
                lid,
                base: sequence,
            })
            .await?;
            self.touch().await?;

            Ok(id)
        })
        .await
    }

    /// Moves the row to the position, deletes it or restores it, and tells its id.
    pub async fn change_row(
        &self,
        writer: &User,
        row: &RowRef,
        position: Option<String>,
        deleted: Option<bool>,
        sequence: i32,
    ) -> laravel::Result<RowId> {
        if let Some(position) = &position {
            check_position(position)?;
        }

        db::transaction(async |_| {
            let application = self.locked_application().await?;
            let schema = self.writable_schema(&application, sequence).await?;
            let marker = self.marker_of(row).await?;
            let id = marker.row_id.clone().expect("a marker names its row");
            let place = placed(&schema, &marker.node_id, self.kind.audience())
                .filter(|place| place.node.attributes.kind == NodeKind::Repetition);
            let AtomData::Row(live) = marker.data else {
                unreachable!("a marker holds a row");
            };
            let Some(place) = place else {
                return Err(laravel::abort_with(410, lang::get!("The form has no such repetition.")));
            };
            if live.deleted && deleted == Some(false) && self.live_rows(&place.node.id).await? >= NodeKind::MAX_ROWS {
                invalid!(deleted => lang::get!("A repetition holds :max rows at most.", max = NodeKind::MAX_ROWS));
            }

            // What changes is the row as its editor was shown it: one that main deleted meanwhile is
            // moved all the same, for the merge to tell of the conflict.
            let shown = match marker.changeset_id == self.id {
                true => None,
                false => self.on_main_at(&place.node.id, Some(&id), sequence).await?,
            };
            let mut changed = match shown.map(|shown| shown.data) {
                Some(AtomData::Row(shown)) => shown,
                _ => live,
            };
            changed.position = position.unwrap_or(changed.position);
            changed.deleted = deleted.unwrap_or(changed.deleted);

            self.put(writer, place.node, Some(&id), AtomData::Row(changed), None, sequence)
                .await?;
            self.touch().await?;

            Ok(id)
        })
        .await
    }

    /// Takes back what the buffer changed of the answer to the field, which is main's again. Of a
    /// choice, what the buffer filled in from it goes with it, but for what its editor customised:
    /// the fields it fills in are told as they are by then.
    pub async fn revert_answer(&self, field: &FieldKey) -> laravel::Result<FilledFields> {
        db::transaction(async |_| {
            let application = self.locked_application().await?;
            self.ensure_open().await?;

            let row = match &field.row {
                Some(row) => self.marker_of(row).await?.row_id,
                None => None,
            };

            self.atoms().filter(at(&field.node, row.as_ref())).delete().await?;

            let schema = application.schema().await?;
            // One that left the form is reverted all the same.
            let filled = match schema.node(&field.node) {
                Some(node) => {
                    self.revert_filled_by(&schema, node, row.as_ref()).await?;

                    self.filled_by(&schema, node, row.as_ref()).await?
                }
                None => FilledFields::default(),
            };
            self.touch().await?;

            Ok(filled)
        })
        .await
    }

    /// Takes back what the buffer changed of the row: its place, its deletion, and what was
    /// written in it. A row the buffer added goes altogether.
    pub async fn revert_row(&self, row: &RowRef) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.locked_application().await?;
            self.ensure_open().await?;

            let row = self.marker_of(row).await?.row_id.expect("a marker names its row");

            self.atoms().filter(ApplicationAtom::row_id.eq(row)).delete().await?;

            self.touch().await
        })
        .await
    }

    /// How many rows of the repetition the changeset sees that aren't deleted: those of main, with
    /// its own markers in their place, and those it added.
    async fn live_rows(&self, repetition: &NodeId) -> laravel::Result<usize> {
        let markers = ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.eq(self.application_id))
            .filter(ApplicationAtom::node_id.eq(repetition) & ApplicationAtom::kind.eq(AtomKind::Row))
            .filter(ApplicationAtom::changeset_id.eq(self.id) | is_live())
            .get()
            .await?;
        let mut deleted: HashMap<Option<RowId>, bool> = HashMap::new();

        for marker in markers {
            let AtomData::Row(row) = marker.data else { continue };

            if marker.changeset_id == self.id || !deleted.contains_key(&marker.row_id) {
                deleted.insert(marker.row_id, row.deleted);
            }
        }

        Ok(deleted.values().filter(|deleted| !**deleted).count())
    }

    /// How many rows the changeset added to the repetition, deleted since or not. Each has the lid
    /// its client named it by, which the markers of the rows of main don't.
    async fn added_rows(&self, repetition: &NodeId) -> laravel::Result<u64> {
        self.atoms()
            .filter(ApplicationAtom::node_id.eq(repetition) & ApplicationAtom::lid.is_not_null())
            .count()
            .await
    }

    pub(super) fn atoms(&self) -> db::Builder<ApplicationAtom> {
        ApplicationAtom::query().filter(ApplicationAtom::changeset_id.eq(self.id))
    }

    /// What is written in the buffer. An atom it didn't fill in comes with what filled in the one of
    /// main it was written over, as its editor was shown it, which the merge writes into it.
    pub(super) async fn written(&self) -> laravel::Result<Vec<ApplicationAtom>> {
        let mut written = self.atoms().get().await?;
        let replaced: Vec<Uuid> = written
            .iter()
            .filter(|atom| atom.filled_from.is_none())
            .filter_map(|atom| atom.replaces_id)
            .collect();

        if replaced.is_empty() {
            return Ok(written);
        }

        let filled: HashMap<Uuid, ApplicationAtom> = ApplicationAtom::query()
            .filter(ApplicationAtom::id.is_in(replaced) & ApplicationAtom::filled_from.is_not_null())
            .get()
            .await?
            .into_iter()
            .map(|atom| (atom.id, atom))
            .collect();

        for atom in written.iter_mut().filter(|atom| atom.filled_from.is_none()) {
            if let Some(replaced) = atom.replaces_id.and_then(|id| filled.get(&id)) {
                atom.filled = replaced.filled.clone();
                atom.filled_from = replaced.filled_from.clone();
            }
        }

        Ok(written)
    }

    /// The application, locked until the transaction ends: a merge waits for the write under way,
    /// and it waits for the merge. The writes go one at a time, as each goes by what the buffer
    /// has: a row takes its id and counts against the others, and a field is filled in over its
    /// answer.
    async fn locked_application(&self) -> laravel::Result<Application> {
        Application::query()
            .filter(Application::id.eq(self.application_id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Refuses a write to a changeset that was merged or discarded since it was read.
    async fn ensure_open(&self) -> laravel::Result<()> {
        let is_open = ApplicationChangeset::query()
            .filter(ApplicationChangeset::id.eq(self.id) & ApplicationChangeset::sequence.is_null())
            .exists()
            .await?;

        match is_open {
            true => Ok(()),
            false => Err(laravel::abort_with(
                409,
                lang::get!("These changes were merged or discarded."),
            )),
        }
    }

    /// The schema of the revision the application answers, as long as the changeset can be
    /// written to from a view of main at the sequence. A view can't be ahead of main, and only
    /// that of a draft is from before anything was merged: a write left over from the draft isn't
    /// one to what was opened since.
    async fn writable_schema(&self, application: &Application, sequence: i32) -> laravel::Result<Schema> {
        self.ensure_open().await?;

        let first = i32::from(self.kind != ChangesetKind::Draft);

        if !(first..=sequence_of(application).await?).contains(&sequence) {
            invalid!(sequence => lang::get!("This page is out of date: load it again."));
        }

        application.schema().await
    }

    /// The id of a row of the repetition that the changeset can see: one it added, or one of
    /// main, deleted or not.
    async fn row_of(&self, repetition: &NodeId, row: &RowRef) -> laravel::Result<RowId> {
        let marker = self.marker_of(row).await?;

        if marker.node_id != *repetition {
            return Err(laravel::abort_with(410, lang::get!("The repetition has no such row.")));
        }

        Ok(marker.row_id.expect("a marker names its row"))
    }

    /// The marker of a row as the changeset sees it.
    async fn marker_of(&self, row: &RowRef) -> laravel::Result<ApplicationAtom> {
        let rows = ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.eq(self.application_id))
            .filter(ApplicationAtom::kind.eq(AtomKind::Row));
        let marker = match row {
            RowRef::Lid(lid) => {
                rows.filter(ApplicationAtom::changeset_id.eq(self.id) & ApplicationAtom::lid.eq(*lid))
                    .first()
                    .await?
            }
            RowRef::Id(id) => {
                // The buffer's own marker comes first, its null `since` sorting ahead of the others.
                rows.filter(ApplicationAtom::row_id.eq(id))
                    .filter(ApplicationAtom::changeset_id.eq(self.id) | is_live())
                    .order_by(ApplicationAtom::since.desc())
                    .first()
                    .await?
            }
        };

        marker.ok_or_else(|| laravel::abort_with(410, lang::get!("There is no such row.")))
    }

    /// What was ever written of the key.
    pub(super) fn on_main(&self, node: &NodeId, row: Option<&RowId>) -> db::Builder<ApplicationAtom> {
        ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.eq(self.application_id))
            .filter(at(node, row))
    }

    /// The atom main had of the key at the sequence, if any.
    pub(super) async fn on_main_at(
        &self,
        node: &NodeId,
        row: Option<&RowId>,
        sequence: i32,
    ) -> laravel::Result<Option<ApplicationAtom>> {
        self.on_main(node, row)
            .filter(ApplicationAtom::since.le(sequence))
            .filter(ApplicationAtom::until.is_null() | ApplicationAtom::until.gt(sequence))
            .first()
            .await
    }

    /// Writes the atom of the key to the buffer, over the one main has. An atom that says what
    /// main says is deleted from the buffer instead, which is how a change is reverted: so is a
    /// field cleared that main has no answer to, and a switch turned off that main never turned on.
    /// `filling` is what fills the field in, for a write that does: any other leaves what the buffer
    /// filled it in with last.
    pub(super) async fn put(
        &self,
        writer: &User,
        node: &Node,
        row: Option<&RowId>,
        data: AtomData,
        filling: Option<Filling>,
        sequence: i32,
    ) -> laravel::Result<()> {
        let main = self.on_main(&node.id, row).filter(is_live()).first().await?;
        // The atom of main its editor was shown, rather than the one main has by now.
        let replaces = self.on_main_at(&node.id, row, sequence).await?;
        let filling = match filling {
            Some(filling) => Some(filling),
            None => {
                let written = self.atoms().filter(at(&node.id, row)).first().await?;

                written.and_then(|atom| atom.filling())
            }
        };
        let stands_for = filling
            .clone()
            .or_else(|| replaces.as_ref().and_then(ApplicationAtom::filling));

        if says_what_main_says(&data, main.as_ref().map(|main| &main.data), node)
            && is_filled_as_main(
                stands_for.as_ref(),
                main.as_ref().and_then(ApplicationAtom::filling).as_ref(),
                node,
            )
        {
            self.atoms().filter(at(&node.id, row)).delete().await?;

            return Ok(());
        }

        let (filled, filled_from) = filling.map(|filling| (filling.with, filling.from)).unzip();

        ApplicationAtom::upsert(
            row!([ApplicationAtom {
                application_id: self.application_id,
                changeset_id: self.id,
                written_by_id: writer.id,
                node_id: node.id.clone(),
                row_id: row.cloned(),
                kind: data.kind(),
                data,
                filled,
                filled_from,
                base: sequence,
                replaces_id: replaces.map(|atom| atom.id),
            }]),
            (
                ApplicationAtom::changeset_id,
                ApplicationAtom::node_id,
                ApplicationAtom::row_id,
                ApplicationAtom::item_id,
            ),
            (
                ApplicationAtom::written_by_id,
                ApplicationAtom::data,
                ApplicationAtom::filled,
                ApplicationAtom::filled_from,
                ApplicationAtom::base,
                ApplicationAtom::replaces_id,
            ),
        )
        .await?;

        Ok(())
    }

    /// Records that it was just written to, which an answer that is taken back leaves no other trace of.
    async fn touch(&self) -> laravel::Result<()> {
        ApplicationChangeset::query()
            .filter(ApplicationChangeset::id.eq(self.id))
            .update()
            .updated_at(laravel::now())
            .await?;

        Ok(())
    }
}

/// The node of the schema an editor writes to, where it is, if it is for the audience.
fn placed<'a>(schema: &'a Schema, node: &NodeId, audience: Audience) -> Option<Placed<'a>> {
    schema
        .placed()
        .into_iter()
        .find(|place| place.node.id == *node)
        .filter(|place| place.node.attributes.audience == audience)
}

/// Refuses a correction to an editor who has another open, as an owner or as a reviewer: the two
/// would hold the same fields.
async fn refuse_second_correction(application: &Application, editor: &User) -> laravel::Result<()> {
    let has_another = ApplicationChangeset::all_open(&ChangesetKind::CORRECTIONS)
        .filter(ApplicationChangeset::application_id.eq(application.id))
        .filter(ApplicationChangeset::author_id.eq(editor.id))
        .exists()
        .await?;

    match has_another {
        true => Err(laravel::abort_with(
            409,
            lang::get!("An application can't be corrected as an owner and as a reviewer at once."),
        )),
        false => Ok(()),
    }
}

/// Whether what is written to the node is what main has there. An answer the node can't show
/// whole is never said again by writing what it shows, which confirms it: a change like any other.
/// A row that is deleted has no place to compare.
pub(super) fn says_what_main_says(data: &AtomData, main: Option<&AtomData>, node: &Node) -> bool {
    match (data, main) {
        (AtomData::Row(marker), Some(AtomData::Row(on_main))) => {
            marker == on_main || (marker.deleted && on_main.deleted)
        }
        (AtomData::Value(answer), Some(AtomData::Value(on_main))) => {
            on_main.is_shown_whole_by(node) && said(Some(answer), node) == said(Some(on_main), node)
        }
        (AtomData::Value(answer), None) => said(Some(answer), node) == said(None, node),
        _ => false,
    }
}

/// Whether what filled in what is written to the node is what filled in what main has there, the
/// answers being held together as `says_what_main_says` does.
pub(super) fn is_filled_as_main(filling: Option<&Filling>, main: Option<&Filling>, node: &Node) -> bool {
    match (filling, main) {
        (Some(filling), Some(on_main)) => {
            filling == on_main
                || (filling.from == on_main.from
                    && on_main.with.is_shown_whole_by(node)
                    && said(Some(&filling.with), node) == said(Some(&on_main.with), node))
        }
        (None, None) => true,
        _ => false,
    }
}

/// What an answer says to the node as it is now, whatever type, unit or labels it was written
/// with: two answers that say the same are the same answer. A switch left blank says it is off,
/// and a list says its options in no order.
pub(super) fn said(answer: Option<&Answer>, node: &Node) -> Option<condition::Value> {
    let said = answer
        .and_then(|answer| answer.shown_as(node))
        .map(|shown| condition::Value::from(&shown));

    match said {
        None if node.attributes.kind.node_type() == NodeType::Boolean => Some(condition::Value::Boolean(false)),
        Some(condition::Value::Choices(mut ids)) => {
            ids.sort_by(|one, other| one.as_str().cmp(other.as_str()));

            Some(condition::Value::Choices(ids))
        }
        said => said,
    }
}

/// The atoms of the key, outside any item.
pub(super) fn at(node: &NodeId, row: Option<&RowId>) -> Condition {
    let row = match row {
        Some(row) => ApplicationAtom::row_id.eq(row),
        None => ApplicationAtom::row_id.is_null(),
    };

    ApplicationAtom::node_id.eq(node) & row & ApplicationAtom::item_id.is_null()
}

pub(super) fn is_live() -> Condition {
    ApplicationAtom::since.is_not_null() & ApplicationAtom::until.is_null()
}

/// Whether a position is a key the client can place a row against, as `fractional-indexing`
/// writes one: in letters and digits, which sort the same way everywhere. Its first letter tells
/// how long its integer part is, from 2 for `a` and `Z` to 27 for `z` and `A`; what follows it,
/// if anything, doesn't end in 0; and it isn't the smallest integer, which nothing goes before.
fn check_position(position: &str) -> laravel::Result<()> {
    let integer = match position.bytes().next() {
        Some(head @ b'a'..=b'z') => usize::from(head - b'a') + 2,
        Some(head @ b'A'..=b'Z') => usize::from(b'Z' - head) + 2,
        _ => usize::MAX,
    };
    let is_smallest = position
        .strip_prefix('A')
        .is_some_and(|rest| rest.len() == 26 && rest.bytes().all(|digit| digit == b'0'));

    if position.len() > 64
        || !position.chars().all(|character| character.is_ascii_alphanumeric())
        || position.len() < integer
        || position[integer..].ends_with('0')
        || is_smallest
    {
        invalid!(position => lang::get!("A position is a key that places the row among the others, 64 characters at most."));
    }

    Ok(())
}
