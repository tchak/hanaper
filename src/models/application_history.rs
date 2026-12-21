use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{
    Application, ApplicationChangeset, ApplicationState, ApplicationTransition, ChangesetKind, Reader, User,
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
    },
    /// An owner or a reviewer sent corrections to the answers.
    Correction { role: Role },
    /// A reviewer answered the fields for the reviewers only. An applicant isn't told.
    Review,
}

impl Application {
    /// The changes of its state and what was merged since it was submitted, the first first. An applicant
    /// isn't told which reviewer changed its state or corrected it, the reviewers staying behind
    /// their team, but is told which of its owners corrected it. Nor are they told that the fields
    /// for the reviewers only were answered.
    pub async fn history(&self, reader: Reader) -> laravel::Result<Vec<HistoryEntry>> {
        let email = |user: &Option<User>| user.as_ref().map(|user| user.email.clone());

        let transitions = self
            .transitions()
            .with(ApplicationTransition::user)
            .order_by(ApplicationTransition::created_at)
            .get()
            .await?;
        let kinds = match reader {
            Reader::Applicant => ChangesetKind::CORRECTIONS.to_vec(),
            Reader::Reviewer => [&ChangesetKind::CORRECTIONS[..], &[ChangesetKind::Review]].concat(),
        };
        let merged = ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(self.id))
            .filter(ApplicationChangeset::kind.is_in(kinds))
            .filter(ApplicationChangeset::sequence.is_not_null())
            .with(ApplicationChangeset::author)
            .order_by(ApplicationChangeset::sequence)
            .get()
            .await?;

        let mut history: Vec<_> = transitions
            .iter()
            .map(|transition| HistoryEntry {
                id: transition.id,
                event: HistoryEvent::StateChange {
                    from_state: transition.from_state,
                    to_state: transition.to_state,
                    reason: transition.reason.clone(),
                },
                user: match reader {
                    Reader::Applicant => None,
                    Reader::Reviewer => email(&transition.user),
                },
                at: transition.created_at,
            })
            .chain(merged.iter().filter_map(|changeset| {
                let event = match changeset.kind {
                    ChangesetKind::OwnerCorrection => HistoryEvent::Correction { role: Role::Owner },
                    ChangesetKind::ReviewerCorrection => HistoryEvent::Correction { role: Role::Reviewer },
                    ChangesetKind::Review => HistoryEvent::Review,
                    // Its submission is a change of state.
                    ChangesetKind::Draft => return None,
                };

                Some(HistoryEntry {
                    id: changeset.id,
                    event,
                    user: match (reader, changeset.kind) {
                        (Reader::Applicant, ChangesetKind::ReviewerCorrection) => None,
                        _ => email(&changeset.author),
                    },
                    at: changeset.merged_at?,
                })
            }))
            .collect();
        history.sort_by_key(|entry| entry.at);

        Ok(history)
    }
}
