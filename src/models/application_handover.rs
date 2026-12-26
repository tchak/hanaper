use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::{
    Application, ApplicationChangeset, ApplicationTransition, ChangesetKind, Repository, Team, TeamMembership, User,
};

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
    /// The reviewer who moved it took that back.
    Undo,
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

impl ApplicationHandover {
    /// How long a reviewer can take back a move: they may not be able to open the application any
    /// longer, and so to move it back.
    const MINUTES_TO_UNDO: i64 = 30;

    /// Until when it can be undone, as long as nobody reviewed the application since.
    pub fn undone_until(&self) -> Timestamp {
        self.created_at.plus(Self::MINUTES_TO_UNDO.minutes())
    }

    /// Whether the user made it to move the application from one of the teams, a moment ago.
    fn is_recent_move_of(user: &User, from_teams: &[Uuid]) -> Condition {
        let since = laravel::now().minus(Self::MINUTES_TO_UNDO.minutes()).timestamp();

        ApplicationHandover::cause.eq(HandoverCause::Move)
            & ApplicationHandover::user_id.eq(user.id)
            & ApplicationHandover::from_team_id.is_in(from_teams.iter().copied())
            & ApplicationHandover::created_at.gt(since)
    }
}

impl Repository {
    /// The applications whose last move the user, who made it, can still undo. They are still in the
    /// team it left, which is still one of the repository's, and nobody has reviewed the application
    /// since: its state is the same, and no reviewer sent or submitted anything.
    pub async fn applications_to_take_back(&self, user: &User) -> laravel::Result<db::Builder<Application>> {
        let teams = self
            .teams()
            .query()
            .has_where(Team::memberships, TeamMembership::user_id.eq(user.id))
            .pluck(Team::id)
            .await?;
        let moved_at = || {
            ApplicationHandover::query()
                .filter(ApplicationHandover::application_id.eq(Application::id))
                .select_column(ApplicationHandover::created_at.max())
        };
        let has_changed_state = Application::transitions.exists_where(ApplicationTransition::created_at.gt(moved_at()));
        let has_been_reviewed = Application::changesets.exists_where(
            ApplicationChangeset::kind.is_in(ChangesetKind::OF_REVIEWERS)
                & ApplicationChangeset::merged_at.gt(moved_at()),
        );

        Ok(self
            .applications()
            .has_where(
                Application::last_handover,
                ApplicationHandover::is_recent_move_of(user, &teams),
            )
            .filter(!has_changed_state & !has_been_reviewed))
    }
}
