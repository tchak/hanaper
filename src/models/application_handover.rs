use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Application, ApplicationChangeset, Team, User};

/// What took an application to a team.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum HandoverCause {
    /// It was submitted, and went where its answers send it.
    Submission,
    /// What an owner corrected sends it to another team.
    Correction,
    /// A reviewer moved it.
    Move,
    /// A reviewer had its answers tell its team again, which may be the one it was with.
    AutomaticRouting,
}

/// What tells which team an application is with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Routed {
    /// Its answers, by the rules of its repository: what its owners correct may send it to another.
    Automatically,
    /// A reviewer, who moved it there. It stays, whatever its answers become.
    Manually,
}

/// An application that went to a team: from which one to which, why, when, by whom and from where.
/// The handovers of an application are the log of the teams it was with, which is only ever added
/// to. They are kept apart from its transitions: its state stays what it is, and its owners aren't
/// told.
#[model]
pub struct ApplicationHandover {
    pub id: Uuid,
    pub application_id: Uuid,
    /// None for its submission, and for a team that was deleted since.
    pub from_team_id: Option<Uuid>,
    /// None for a team that was deleted since.
    pub to_team_id: Option<Uuid>,
    pub cause: HandoverCause,
    /// What tells its team from then on.
    pub routed: Routed,
    /// The changeset whose merge took it there, for what its answers did.
    pub changeset_id: Option<Uuid>,
    pub user_id: Uuid,
    /// What it was made from, as `ApplicationTransition` keeps it.
    pub user_agent: String,
    pub created_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub from_team: BelongsTo<Option<Team>>,
    #[belongs_to]
    pub to_team: BelongsTo<Option<Team>>,
    #[belongs_to]
    pub changeset: BelongsTo<Option<ApplicationChangeset>>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
