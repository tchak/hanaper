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

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HistoryEvent {
    StateChange {
        from_state: ApplicationState,
        to_state: ApplicationState,
        /// Why the reviewer made it, which every reader is told.
        reason: Option<String>,
    },
    /// An owner sent corrections to the answers.
    Correction,
}

impl Application {
    /// The changes of its state and the corrections its owners sent, the first first. An applicant
    /// isn't told who changed its state, the reviewers staying behind their team, but is told which
    /// of its owners corrected it.
    pub async fn history(&self, reader: Reader) -> laravel::Result<Vec<HistoryEntry>> {
        let email = |user: &Option<User>| user.as_ref().map(|user| user.email.clone());

        let transitions = self
            .transitions()
            .with(ApplicationTransition::user)
            .order_by(ApplicationTransition::created_at)
            .get()
            .await?;
        let corrections = ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(self.id))
            .filter(ApplicationChangeset::kind.eq(ChangesetKind::OwnerCorrection))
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
            .chain(corrections.iter().filter_map(|correction| {
                Some(HistoryEntry {
                    id: correction.id,
                    event: HistoryEvent::Correction,
                    user: email(&correction.author),
                    at: correction.merged_at?,
                })
            }))
            .collect();
        history.sort_by_key(|entry| entry.at);

        Ok(history)
    }
}
