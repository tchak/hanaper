use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Application, RepositoryRevision, User};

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
    pub updated_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub author: BelongsTo<Option<User>>,
    #[belongs_to]
    pub repository_revision: BelongsTo<Option<RepositoryRevision>>,
}

impl ApplicationChangeset {
    pub fn is_open(&self) -> bool {
        self.sequence.is_none()
    }
}
