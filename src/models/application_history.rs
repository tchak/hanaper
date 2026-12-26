use std::collections::HashMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::schema::{NodeId, Unit};
use crate::models::{
    Answers, Application, ApplicationAtom, ApplicationChangeset, ApplicationHandover, ApplicationState,
    ApplicationTransition, AtomData, ChangesetKind, FilledFrom, Form, HandoverCause, Reader, RepositoryRevision, RowId,
    Schema, Shown, Team, User,
};

/// Something that happened to an application, as a reader is told of it.
#[derive(Clone, Debug, Serialize)]
pub struct HistoryEntry {
    pub id: Uuid,
    #[serde(flatten)]
    pub event: HistoryEvent,
    /// The email address of who did it, if anyone did and the reader is told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    pub at: Timestamp,
}

/// As whom somebody corrected an application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Reviewer,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HistoryEvent {
    StateChange {
        from_state: ApplicationState,
        to_state: ApplicationState,
        /// Why the reviewer made it, which every reader is told.
        reason: Option<String>,
        /// Whether nobody made it: the application went on by itself once it was submitted.
        automatic: bool,
        /// The team its answers sent the application to as it was submitted, for a reviewer.
        #[serde(skip_serializing_if = "Option::is_none")]
        team: Option<String>,
    },
    /// An owner or a reviewer sent corrections to the answers.
    Correction {
        role: Role,
        /// The team that the corrected answers sent the application to, when it was with another,
        /// for a reviewer.
        #[serde(skip_serializing_if = "Option::is_none")]
        team: Option<String>,
    },
    /// A reviewer answered the fields for the reviewers only. An applicant isn't told.
    Review,
    /// A reviewer moved the application to another team, or had its answers tell its team again. An
    /// applicant isn't told.
    Handover {
        cause: HandoverCause,
        /// The team it left, and the one it went to, which may be the same. None for a team that was
        /// deleted since.
        from_team: Option<String>,
        to_team: Option<String>,
    },
}

/// What a merge changed of an application: main as it found it and as it left it, both on the
/// revision the application answered then, which is how whoever made it saw them.
#[derive(Debug)]
pub struct MergedChanges {
    pub entry: HistoryEntry,
    pub schema: Schema,
    pub before: Form,
    pub after: Form,
}

/// An answer that main had to a field at some point, as a reader is told of it.
#[derive(Clone, Debug, Serialize)]
pub struct AnswerVersion {
    pub id: Uuid,
    /// What it was sent with. None when the merge changed a field that its author doesn't write to,
    /// by filling it in or by hiding it: they didn't answer it, nor are they told of it.
    pub kind: Option<ChangesetKind>,
    /// The email address of who wrote it, if the reader is told.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// When it came to main.
    pub at: Timestamp,
    /// The answer as the revision it was merged on shows it, counted in the unit the field had
    /// there. None for a field that was cleared.
    pub answer: Option<Shown>,
    pub unit: Option<Unit>,
    /// What filled the field in with it, when nobody gave it otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filled_from: Option<FilledBy>,
}

/// What filled a field in, as a reader is told of it.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum FilledBy {
    /// The option that was picked of a choice, by the label the choice had. None for one that the
    /// form didn't have any longer.
    Option { choice: Option<String> },
    /// The link the application was started from.
    Query,
}

impl HistoryEntry {
    /// The entry of a changeset that was merged. None for one the reader isn't told of, and for a
    /// draft, whose submission is a change of state.
    fn of_merge(changeset: &ApplicationChangeset, reader: Reader) -> Option<HistoryEntry> {
        let event = match changeset.kind {
            ChangesetKind::OwnerCorrection => HistoryEvent::Correction {
                role: Role::Owner,
                team: None,
            },
            ChangesetKind::ReviewerCorrection => HistoryEvent::Correction {
                role: Role::Reviewer,
                team: None,
            },
            ChangesetKind::Review if reader == Reader::Reviewer => HistoryEvent::Review,
            ChangesetKind::Review | ChangesetKind::Draft => return None,
        };

        Some(HistoryEntry {
            id: changeset.id,
            event,
            user: reader.told_of(changeset.kind, &changeset.author),
            at: changeset.merged_at?,
        })
    }
}

impl FilledBy {
    fn of(from: &FilledFrom, schema: &Schema, reader: Reader) -> FilledBy {
        match from {
            FilledFrom::Option { node, .. } => FilledBy::Option {
                choice: schema
                    .node(node)
                    .filter(|choice| reader.reads(choice.attributes.audience))
                    .map(|choice| choice.attributes.label.clone()),
            },
            FilledFrom::Query => FilledBy::Query,
        }
    }
}

impl Reader {
    /// The email address of who wrote or merged something of the kind, if the reader is told: the
    /// reviewers stay behind their team for an applicant.
    fn told_of(self, kind: ChangesetKind, user: &Option<User>) -> Option<String> {
        match self {
            Reader::Applicant if ChangesetKind::OF_REVIEWERS.contains(&kind) => None,
            _ => email(user),
        }
    }
}

impl Application {
    /// The changes of its state and what was merged since it was submitted, the first first. An applicant
    /// isn't told which reviewer changed its state or corrected it, the reviewers staying behind
    /// their team, but is told which of its owners corrected it. Nor are they told that the fields
    /// for the reviewers only were answered, or which teams the application was with.
    pub async fn history(&self, reader: Reader) -> laravel::Result<Vec<HistoryEntry>> {
        let mut transitions = self.transitions().with(ApplicationTransition::user).get().await?;
        // Those made at once, on its submission, each leave a later state than the one before. Their
        // ids don't tell: they are random within a millisecond.
        transitions.sort_by_key(|transition| (transition.created_at, transition.from_state as u8));
        let merged = ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(self.id))
            .filter(ApplicationChangeset::sequence.is_not_null())
            .with(ApplicationChangeset::author)
            .order_by(ApplicationChangeset::sequence)
            .get()
            .await?;
        let handovers = match reader {
            Reader::Applicant => Vec::new(),
            Reader::Reviewer => {
                self.handovers()
                    .with((
                        ApplicationHandover::from_team,
                        ApplicationHandover::to_team,
                        ApplicationHandover::user,
                    ))
                    .order_by(ApplicationHandover::created_at)
                    .order_by(ApplicationHandover::id)
                    .get()
                    .await?
            }
        };
        // Where what was merged sent the application.
        let sent_to = |changeset: Uuid| {
            handovers
                .iter()
                .find(|handover| handover.changeset_id == Some(changeset))
                .and_then(|handover| name(&handover.to_team))
        };
        let draft = merged.iter().find(|changeset| changeset.kind == ChangesetKind::Draft);

        let mut history: Vec<_> = transitions
            .iter()
            .map(|transition| HistoryEntry {
                id: transition.id,
                event: HistoryEvent::StateChange {
                    from_state: transition.from_state,
                    to_state: transition.to_state,
                    reason: transition.reason.clone(),
                    automatic: transition.is_automatic(),
                    team: draft
                        .filter(|_| transition.from_state == ApplicationState::Draft)
                        .and_then(|draft| sent_to(draft.id)),
                },
                user: match reader {
                    Reader::Applicant => None,
                    Reader::Reviewer => email(&transition.user),
                },
                at: transition.created_at,
            })
            .chain(merged.iter().filter_map(|changeset| {
                let mut entry = HistoryEntry::of_merge(changeset, reader)?;

                if let HistoryEvent::Correction { team, .. } = &mut entry.event {
                    *team = sent_to(changeset.id);
                }

                Some(entry)
            }))
            // The others go with what was merged.
            .chain(
                handovers
                    .iter()
                    .filter(|handover| handover.changeset_id.is_none())
                    .map(|handover| HistoryEntry {
                        id: handover.id,
                        event: HistoryEvent::Handover {
                            cause: handover.cause,
                            from_team: name(&handover.from_team),
                            to_team: name(&handover.to_team),
                        },
                        user: Some(handover.user.email.clone()),
                        at: handover.created_at,
                    }),
            )
            .collect();
        history.sort_by_key(|entry| entry.at);

        Ok(history)
    }

    /// What the merge of one of its changesets changed. None for one that isn't in the history the
    /// reader is told: see `history`.
    pub async fn changes_merged_in(
        &self,
        changeset: &ApplicationChangeset,
        reader: Reader,
    ) -> laravel::Result<Option<MergedChanges>> {
        let mut changeset = changeset.clone();
        changeset.load(ApplicationChangeset::author).await?;

        let (Some(entry), Some(sequence), Some(revision)) = (
            HistoryEntry::of_merge(&changeset, reader).filter(|_| changeset.application_id == self.id),
            changeset.sequence,
            changeset.repository_revision_id,
        ) else {
            return Ok(None);
        };
        let schema = RepositoryRevision::find_or_fail(revision).await?.schema;
        let before = Answers::as_of(self, sequence - 1).await?.on(&schema);
        let after = Answers::as_of(self, sequence).await?.on(&schema);

        Ok(Some(MergedChanges {
            entry,
            schema,
            before,
            after,
        }))
    }

    /// Every answer main had to the field, in the row for one in a repetition, the first first.
    /// None for what isn't a field of the form, or not one for the reader. A merge that filled in a
    /// field its reviewers had customised left their answer as it was, and is left out.
    pub async fn versions_of(
        &self,
        field: &NodeId,
        row: Option<&RowId>,
        reader: Reader,
    ) -> laravel::Result<Option<Vec<AnswerVersion>>> {
        let schema = self.schema().await?;
        let is_theirs = schema
            .node(field)
            .is_some_and(|node| node.attributes.kind.is_field() && reader.reads(node.attributes.audience));

        if !is_theirs {
            return Ok(None);
        }

        let atoms = ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.eq(self.id))
            .filter(ApplicationAtom::node_id.eq(field))
            .filter(match row {
                Some(row) => ApplicationAtom::row_id.eq(row),
                None => ApplicationAtom::row_id.is_null(),
            })
            .filter(ApplicationAtom::since.is_not_null())
            .with((ApplicationAtom::changeset, ApplicationAtom::written_by))
            .order_by(ApplicationAtom::since)
            .get()
            .await?;
        let revisions: HashMap<Uuid, Schema> = RepositoryRevision::query()
            .filter(RepositoryRevision::id.is_in(atoms.iter().filter_map(|atom| atom.changeset.repository_revision_id)))
            .get()
            .await?
            .into_iter()
            .map(|revision| (revision.id, revision.schema))
            .collect();

        let versions = atoms
            .iter()
            .enumerate()
            .filter_map(|(index, atom)| {
                let AtomData::Value(answer) = &atom.data else {
                    return None;
                };
                let schema = revisions.get(&atom.changeset.repository_revision_id?)?;
                let node = schema.node(field)?;
                let is_theirs =
                    atom.changeset.kind.audience() == node.attributes.audience && !node.attributes.read_only;
                let previous = index.checked_sub(1).map(|previous| &atoms[previous]);
                // An answer that is given to a field keeps what filled it in before.
                let filling = atom
                    .filling()
                    .filter(|filling| previous.and_then(ApplicationAtom::filling).as_ref() != Some(filling));
                let is_as_filled = filling
                    .as_ref()
                    .is_some_and(|filling| filling.is_answered(&atom.data, node));

                if filling.is_some() && !is_as_filled && previous.is_some_and(|previous| previous.data == atom.data) {
                    return None;
                }

                Some(AnswerVersion {
                    id: atom.id,
                    kind: is_theirs.then_some(atom.changeset.kind),
                    user: is_theirs
                        .then(|| reader.told_of(atom.changeset.kind, &atom.written_by))
                        .flatten(),
                    at: atom.changeset.merged_at?,
                    answer: answer.shown_as(node),
                    unit: node.attributes.kind.unit(),
                    filled_from: filling
                        .filter(|_| is_as_filled)
                        .map(|filling| FilledBy::of(&filling.from, schema, reader)),
                })
            })
            .collect();

        Ok(Some(versions))
    }
}

fn name(team: &Option<Team>) -> Option<String> {
    team.as_ref().map(|team| team.name.clone())
}

fn email(user: &Option<User>) -> Option<String> {
    user.as_ref().map(|user| user.email.clone())
}
