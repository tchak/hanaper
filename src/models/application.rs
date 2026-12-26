use std::collections::HashMap;

use laravel::db::{self, Condition, col};
use laravel::lang;
use laravel::mail;
use laravel::model::{BelongsTo, BelongsToMany, HasMany, HasOne, create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::mail::InvitedToApplication;
use crate::models::{
    Answers, ApplicationChangeset, ApplicationHandover, ApplicationLabel, ChangesetKind, HandoverCause, Invitation,
    Invites, LinkAnswers, OnSubmission, Organization, Repository, RepositoryLabel, RepositoryRevision, Routed, Schema,
    Team, TeamMembership, User, UserAgent, UserEmail, invitation, validation,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationState {
    Draft,
    Submitted,
    UnderReview,
    Approved,
    Rejected,
    Dismissed,
}

impl ApplicationState {
    /// The states of an application that still awaits a decision. It answers the form as it is
    /// published until then, and keeps the one it was decided on.
    pub const PENDING: [ApplicationState; 3] = [
        ApplicationState::Draft,
        ApplicationState::Submitted,
        ApplicationState::UnderReview,
    ];

    /// Whether an application in this state may go to the other one. Past its draft, each step
    /// can be taken back: a review to the submission, and a decision to the review.
    pub fn can_become(self, other: ApplicationState) -> bool {
        use ApplicationState::{Approved, Dismissed, Draft, Rejected, Submitted, UnderReview};

        match self {
            Draft => other == Submitted,
            Submitted => other == UnderReview,
            UnderReview => matches!(other, Submitted | Approved | Rejected | Dismissed),
            Approved | Rejected | Dismissed => other == UnderReview,
        }
    }

    /// What it is called, as the page of an application shows it.
    pub fn name(self) -> String {
        match self {
            ApplicationState::Draft => lang::get!("Draft"),
            ApplicationState::Submitted => lang::get!("Submitted"),
            ApplicationState::UnderReview => lang::get!("Under review"),
            ApplicationState::Approved => lang::get!("Approved"),
            ApplicationState::Rejected => lang::get!("Rejected"),
            ApplicationState::Dismissed => lang::get!("Dismissed"),
        }
    }
}

/// How the review of an application ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Approved,
    Rejected,
    Dismissed,
}

impl Decision {
    /// The state the decision leaves the application in.
    pub fn state(self) -> ApplicationState {
        match self {
            Decision::Approved => ApplicationState::Approved,
            Decision::Rejected => ApplicationState::Rejected,
            Decision::Dismissed => ApplicationState::Dismissed,
        }
    }
}

/// What a user sends in answer to a repository, such as an application for a job or a grant. Not
/// to be confused with `laravel::Application`, the framework's own.
#[model]
pub struct Application {
    pub id: Uuid,
    pub repository_revision_id: Uuid,
    #[default]
    pub state: ApplicationState,
    pub submitted_at: Option<Timestamp>,
    pub submitted_by_id: Option<Uuid>,
    pub submitted_repository_revision_id: Option<Uuid>,
    pub team_id: Option<Uuid>,
    /// What tells which team it is with.
    #[default]
    pub routed: Routed,
    /// When the application was put under review. Like what follows, it tells how the application
    /// came to the state it is in: its transitions tell the rest.
    pub review_started_at: Option<Timestamp>,
    pub review_started_by_id: Option<Uuid>,
    /// When the application was approved, rejected or dismissed.
    pub decided_at: Option<Timestamp>,
    pub decided_by_id: Option<Uuid>,
    /// How many ids of rows and items were handed out, to every changeset of the application: see
    /// `RowId`.
    #[default]
    pub next_id: i64,
    /// When the owners of a draft were told that it is about to be deleted. It only counts until the
    /// draft is written to again: see `retention`.
    pub expiry_warned_at: Option<Timestamp>,
    /// The closing time of its repository the owners of a draft were told of: see `closing`.
    pub closing_warned_of: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    /// The revision of the repository the application answers: the one that is published for as
    /// long as the application is pending, see `ApplicationState::PENDING`.
    #[belongs_to]
    pub repository_revision: BelongsTo<RepositoryRevision>,
    /// The owner who submitted the application.
    #[belongs_to]
    pub submitted_by: BelongsTo<Option<User>>,
    /// The revision the application answered when it was submitted. It stays, while the revision
    /// the application answers follows what is published.
    #[belongs_to]
    pub submitted_repository_revision: BelongsTo<Option<RepositoryRevision>>,
    /// The team of the repository the application is with, which reviews it: the one it was
    /// submitted to, until it goes to another.
    #[belongs_to]
    pub team: BelongsTo<Option<Team>>,
    /// The reviewer who put the application under review. None when it was on its submission.
    #[belongs_to]
    pub review_started_by: BelongsTo<Option<User>>,
    /// The reviewer who approved, rejected or dismissed the application. None when it was approved
    /// on its submission.
    #[belongs_to]
    pub decided_by: BelongsTo<Option<User>>,
    #[has_many]
    pub ownerships: HasMany<ApplicationOwnership>,
    /// The people its owners asked to own it with them, who haven't accepted.
    #[has_many]
    pub invitations: HasMany<ApplicationInvitation>,
    /// Each change of its state since it was started, as it was made.
    #[has_many]
    pub transitions: HasMany<ApplicationTransition>,
    /// Each time it went to a team, since it was submitted.
    #[has_many]
    pub handovers: HasMany<ApplicationHandover>,
    #[has_one(latest_of_many = ApplicationHandover::created_at)]
    pub last_handover: HasOne<Option<ApplicationHandover>>,
    /// What was merged to it, and what its editors have open.
    #[has_many]
    pub changesets: HasMany<ApplicationChangeset>,
    /// What its reviewers marked it with, among its repository's labels. Its owners don't see them.
    #[belongs_to_many]
    pub labels: BelongsToMany<RepositoryLabel, ApplicationLabel>,
}

impl Application {
    /// Starts an application to the repository's active revision, owned by the user. A closed
    /// repository refuses it.
    pub async fn start(repository: &Repository, user: &User) -> laravel::Result<Application> {
        Application::start_from(&LinkAnswers::default(), repository, user).await
    }

    /// Starts an application as `start` does, from a link whose answers fill in its draft.
    pub async fn start_from(link: &LinkAnswers, repository: &Repository, user: &User) -> laravel::Result<Application> {
        db::transaction(async |_| {
            // A publication waits here, and is waited for: it moves the pending applications to
            // the revision it publishes, and would miss one started meanwhile on the one before.
            // So does a closure, which the repository as it was read may not know of.
            let repository = Repository::query()
                .filter(Repository::id.eq(repository.id))
                .shared_lock()
                .first_or_fail()
                .await?;

            if !repository.accepts_applications() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This repository is closed and no longer accepts applications."),
                ));
            }

            let application = create!(Application {
                repository_revision_id: repository.active_revision_id().await?
            })
            .await?;

            create!(ApplicationOwnership {
                application: &application,
                user
            })
            .await?;
            let draft = ApplicationChangeset::open_draft(&application).await?;

            if !link.is_empty() {
                draft.fill_in_from(link, user, &application.schema().await?).await?;
            }

            Ok(application)
        })
        .await
    }

    pub fn with_owner(user: &User) -> db::Builder<Application> {
        Application::query().has_where(Application::ownerships, ApplicationOwnership::user_id.eq(user.id))
    }

    /// What a reviewer gets to see: the applications submitted to one of the user's teams.
    pub fn submitted_to_team_of(user: &User) -> Condition {
        Application::submitted_at.is_not_null()
            & Application::team.exists_where(Team::memberships.exists_where(TeamMembership::user_id.eq(user.id)))
    }

    /// Takes the user off the application's owners, as long as somebody else still owns it.
    pub async fn remove_owner(&self, ownership: ApplicationOwnership) -> laravel::Result<()> {
        db::transaction(async |_| {
            // Removals of the same application wait for each other here, so two owners leaving at
            // once can't leave it to nobody.
            self.locked().await?;

            let others = self.ownerships().filter(ApplicationOwnership::id.ne(ownership.id));

            if !others.exists().await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("An application must keep at least one owner."),
                ));
            }

            // Their correction goes with what let them open it.
            ApplicationChangeset::all_open(&[ChangesetKind::OwnerCorrection])
                .filter(ApplicationChangeset::application_id.eq(self.id))
                .filter(ApplicationChangeset::author_id.eq(ownership.user_id))
                .delete()
                .await?;

            ownership.delete().await
        })
        .await
    }

    /// Whether the user is in the team the application was submitted to.
    pub async fn is_reviewed_by(&self, user: &User) -> laravel::Result<bool> {
        Application::query()
            .filter(Application::id.eq(self.id))
            .filter(Application::submitted_to_team_of(user))
            .exists()
            .await
    }

    pub async fn is_owned_by(&self, user: &User) -> laravel::Result<bool> {
        self.ownerships()
            .filter(ApplicationOwnership::user_id.eq(user.id))
            .exists()
            .await
    }

    /// The repository each of the applications was made to, with its organization, by the id of
    /// the revision the application answers. The revisions are not read: each comes with the
    /// schema of a whole form.
    pub async fn repositories_of(applications: &[Application]) -> laravel::Result<HashMap<Uuid, Repository>> {
        let revisions: Vec<Uuid> = applications
            .iter()
            .map(|application| application.repository_revision_id)
            .collect();

        let repository_ids = db::table("repository_revisions")
            .filter(col("id").is_in(&revisions))
            .select(["id", "repository_id"])
            .get::<(Uuid, Uuid)>()
            .await?;

        let repositories: HashMap<Uuid, Repository> = Repository::query()
            .with(Repository::organization)
            .filter(Repository::id.is_in(repository_ids.iter().map(|(_, repository)| *repository)))
            .get()
            .await?
            .into_iter()
            .map(|repository| (repository.id, repository))
            .collect();

        Ok(repository_ids
            .into_iter()
            .filter_map(|(revision, repository)| Some((revision, repositories.get(&repository)?.clone())))
            .collect())
    }

    /// The repository the application was made to.
    pub async fn repository(&self) -> laravel::Result<Repository> {
        Repository::query()
            .has_where(
                Repository::revisions,
                RepositoryRevision::id.eq(self.repository_revision_id),
            )
            .first_or_fail()
            .await
    }

    /// The schema of the revision the application answers. Its revisions are not read whole: see
    /// `repositories_of`.
    pub async fn schema(&self) -> laravel::Result<Schema> {
        schema_of(self.repository_revision_id).await
    }

    /// The schema of the revision the application answered when it was submitted, once it is.
    pub async fn submitted_schema(&self) -> laravel::Result<Option<Schema>> {
        match self.submitted_repository_revision_id {
            Some(revision) => Ok(Some(schema_of(revision).await?)),
            None => Ok(None),
        }
    }

    pub fn can_be_submitted(&self) -> bool {
        self.state == ApplicationState::Draft
    }

    /// Submits a draft in the name of the user, who is one of its owners, to the team its answers
    /// send it to: see `Repository::route`. It then goes as far as the repository takes it on its own: see `OnSubmission`.
    pub async fn submit(&mut self, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            // Changing the default team or a rule waits here, so the application reaches the one read. The
            // repository is locked before the application, as a publication does: it moves the
            // pending applications to the revision it publishes.
            let repository = Repository::query()
                .has_where(
                    Repository::revisions,
                    RepositoryRevision::id.eq(self.repository_revision_id),
                )
                .lock_for_update()
                .first_or_fail()
                .await?;

            // Submissions of the same application wait for each other here, so that it keeps the
            // date, the author and the team of the first one.
            let mut current = self.locked().await?;

            if !current.can_be_submitted() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This application has already been submitted."),
                ));
            }

            if !repository.accepts_submissions() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This repository is closed and no longer accepts applications."),
                ));
            }

            if repository.default_team_id.is_none() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This repository has no team to review applications yet."),
                ));
            }

            // The revision is the one the application answers now: a publication may have moved
            // it since it was read.
            let submitted_at: Timestamp = laravel::now().into();

            ApplicationChangeset::open_draft_of(&current)
                .await?
                .ok_or_else(|| laravel::abort_with(409, lang::get!("This application has already been submitted.")))?
                .merge_draft(&mut current, &repository, user, user_agent, submitted_at)
                .await?;

            update!(self {
                state: ApplicationState::Submitted,
                submitted_at,
                submitted_by: user,
                submitted_repository_revision_id: current.repository_revision_id,
                repository_revision_id: current.repository_revision_id,
                team_id: current.team_id,
            })
            .await?;

            self.record_transition(current.state, None, Some(user), user_agent, submitted_at)
                .await?;

            self.go_on(repository.on_submission, submitted_at).await
        })
        .await
    }

    /// Hands the application, which is locked, over to another team of its repository. What the
    /// members of the one it leaves have open as its reviewers is discarded, but for those who are
    /// in both.
    pub(super) async fn hand_over(
        &mut self,
        team: Uuid,
        cause: HandoverCause,
        changeset: Option<Uuid>,
        user: &User,
        user_agent: &UserAgent,
        at: Timestamp,
    ) -> laravel::Result<()> {
        let from_team = self.team_id;

        update!(self { team_id: team }).await?;
        self.record_handover(from_team, cause, changeset, user, user_agent, at)
            .await?;

        let members = TeamMembership::query()
            .filter(TeamMembership::team_id.eq(team))
            .pluck(TeamMembership::user_id)
            .await?;

        ApplicationChangeset::all_open(&ChangesetKind::OF_REVIEWERS)
            .filter(ApplicationChangeset::application_id.eq(self.id))
            .filter(ApplicationChangeset::author_id.is_not_in(members))
            .delete()
            .await?;

        Ok(())
    }

    /// Whether a reviewer can move it to another team: once it is submitted, until it is decided on.
    pub fn can_be_handed_over(&self) -> bool {
        matches!(self.state, ApplicationState::Submitted | ApplicationState::UnderReview)
    }

    /// Moves the application to the team, another one of its repository, in the name of the user, who
    /// reviews it and may not be in that team. Its state stays what it is, and it stays with the
    /// team whatever its owners correct: see `Routed`.
    pub async fn move_to(&mut self, team: &Team, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            let (repository, current) = self.locked_for_handover(user).await?;

            // The team stays assigned, and keeps a member, for as long as the repository is locked.
            if !repository
                .teams_to_hand_over_to(&current)
                .filter(Team::id.eq(team.id))
                .exists()
                .await?
            {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Choose another of the repository's teams, with at least one member."),
                ));
            }

            // What is written is compared with the application as it is, not as it was read.
            *self = current;
            update!(self {
                routed: Routed::Manually
            })
            .await?;

            self.hand_over(
                team.id,
                HandoverCause::Move,
                None,
                user,
                user_agent,
                laravel::now().into(),
            )
            .await
        })
        .await
    }

    /// Has the answers of the application tell its team again, in the name of the user, who reviews
    /// it: it goes at once where they send it.
    pub async fn route_automatically(&mut self, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            let (repository, current) = self.locked_for_handover(user).await?;

            if current.routed == Routed::Automatically {
                return Err(changed_meanwhile());
            }

            let team = current.team_by_answers(&repository).await?.or_abort(409)?;

            *self = current;
            update!(self {
                routed: Routed::Automatically
            })
            .await?;

            self.hand_over(
                team,
                HandoverCause::AutomaticRouting,
                None,
                user,
                user_agent,
                laravel::now().into(),
            )
            .await
        })
        .await
    }

    /// Whether the user, who moved it, can still take that back: see
    /// `Repository::applications_to_take_back`.
    pub async fn can_be_taken_back_by(&self, user: &User, repository: &Repository) -> laravel::Result<bool> {
        repository
            .applications_to_take_back(user)
            .await?
            .filter(Application::id.eq(self.id))
            .exists()
            .await
    }

    /// Undoes the last move of the application, in the name of the user, who made it: it is with the
    /// team it left again, and what told its team then does.
    pub async fn undo_move(&mut self, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            let repository = self.repository_in_share().await?;
            let current = self.locked().await?;

            if !current.can_be_taken_back_by(user, &repository).await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!(
                        "This move can no longer be undone. Ask the team that has the application now to move it back."
                    ),
                ));
            }

            // It went to a team as it was submitted, before it was ever moved.
            let last = current
                .handovers()
                .order_by(ApplicationHandover::created_at.desc())
                .limit(2)
                .get()
                .await?;
            let [undone, before] = &last[..] else {
                return Err(laravel::abort(409));
            };
            let team = undone.from_team_id.or_abort(409)?;

            *self = current;
            update!(self { routed: before.routed }).await?;

            self.hand_over(team, HandoverCause::Undo, None, user, user_agent, laravel::now().into())
                .await
        })
        .await
    }

    /// The team its answers, as they are on main, send it to.
    pub async fn team_by_answers(&self, repository: &Repository) -> laravel::Result<Option<Uuid>> {
        let schema = self.schema().await?;
        let form = Answers::main(self).await?.on(&schema);

        repository.route(self, &schema, &form).await
    }

    /// The application as it is now, locked for the user to hand it over, and its repository, whose
    /// teams, their members and its rules stay as they are meanwhile.
    async fn locked_for_handover(&self, user: &User) -> laravel::Result<(Repository, Application)> {
        let repository = self.repository_in_share().await?;
        let current = self.locked().await?;

        if !current.can_be_handed_over() {
            return Err(changed_meanwhile());
        }
        // It may have gone to another team since it was read.
        if !current.is_reviewed_by(user).await? {
            return Err(laravel::abort(404));
        }

        Ok((repository, current))
    }

    /// The repository of the application, locked in share, which is done before the application is.
    async fn repository_in_share(&self) -> laravel::Result<Repository> {
        Repository::query()
            .has_where(
                Repository::revisions,
                RepositoryRevision::id.eq(self.repository_revision_id),
            )
            .shared_lock()
            .first_or_fail()
            .await
    }

    /// Adds to the log that the application went to the team it is with now. What changes its team
    /// calls it in the same transaction, with the application locked.
    pub(super) async fn record_handover(
        &self,
        from_team: Option<Uuid>,
        cause: HandoverCause,
        changeset: Option<Uuid>,
        user: &User,
        user_agent: &UserAgent,
        at: Timestamp,
    ) -> laravel::Result<()> {
        create!(ApplicationHandover {
            application: self,
            from_team_id: from_team,
            to_team_id: self.team_id,
            cause,
            routed: self.routed,
            changeset_id: changeset,
            user,
            user_agent: user_agent.as_str(),
            created_at: at,
        })
        .await?;

        Ok(())
    }

    /// Takes the application, which was just submitted, as far as its repository does without its
    /// reviewers, in nobody's name. No application goes back to being a draft, so this is done
    /// once, whatever becomes of it later.
    async fn go_on(&mut self, on_submission: OnSubmission, submitted_at: Timestamp) -> laravel::Result<()> {
        if on_submission == OnSubmission::Wait {
            return Ok(());
        }

        let user_agent = UserAgent::new("redpoll (submission)");

        self.mark_under_review(None, &user_agent, submitted_at).await?;

        // An approval takes the same answers from the reviewers whoever makes it.
        if on_submission == OnSubmission::Approve && !self.lacks_review().await? {
            self.mark_decided(Decision::Approved, None, None, &user_agent, submitted_at)
                .await?;
        }

        Ok(())
    }

    /// Whether its owners can still correct it: once it is submitted, until its review starts.
    pub fn can_be_corrected(&self) -> bool {
        self.state == ApplicationState::Submitted
    }

    pub fn can_be_put_under_review(&self) -> bool {
        self.state == ApplicationState::Submitted
    }

    /// Puts a submitted application under review, in the name of the user. The corrections its
    /// owners and its reviewers haven't sent are discarded.
    pub async fn start_review(&mut self, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            let current = self.locked().await?;

            if !current.can_be_put_under_review() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Only an application that was submitted can be put under review."),
                ));
            }

            ApplicationChangeset::all_open(&ChangesetKind::CORRECTIONS)
                .filter(ApplicationChangeset::application_id.eq(self.id))
                .delete()
                .await?;

            // What is written is compared with the application as it is, not as it was read.
            *self = current;

            self.mark_under_review(Some(user), user_agent, laravel::now().into())
                .await
        })
        .await
    }

    /// Puts the application under review, which is locked and as it is now.
    async fn mark_under_review(
        &mut self,
        user: Option<&User>,
        user_agent: &UserAgent,
        review_started_at: Timestamp,
    ) -> laravel::Result<()> {
        let from_state = self.state;

        update!(self {
            state: ApplicationState::UnderReview,
            review_started_at,
            review_started_by_id: user.map(|user| user.id),
        })
        .await?;

        self.record_transition(from_state, None, user, user_agent, review_started_at)
            .await
    }

    pub fn can_have_its_review_cancelled(&self) -> bool {
        self.state == ApplicationState::UnderReview
    }

    /// Takes an application under review back to submitted, in the name of the user, as if its
    /// review had not started. Its transitions keep that it had.
    pub async fn cancel_review(&mut self, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            let current = self.locked().await?;

            if !current.can_have_its_review_cancelled() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Only an application under review can have its review cancelled."),
                ));
            }

            update!(self {
                state: ApplicationState::Submitted,
                review_started_at: None::<Timestamp>,
                review_started_by_id: None::<Uuid>,
                repository_revision_id: current.repository_revision_id,
            })
            .await?;

            self.record_transition(current.state, None, Some(user), user_agent, laravel::now().into())
                .await
        })
        .await
    }

    pub fn can_be_decided_on(&self) -> bool {
        self.state == ApplicationState::UnderReview
    }

    /// Whether a field for the reviewers only that has to be answered isn't, on main as it is now.
    /// An application can't be decided on until each is.
    pub async fn lacks_review(&self) -> laravel::Result<bool> {
        let schema = self.schema().await?;
        let form = Answers::main(self).await?.on(&schema);

        Ok(validation::lacks_review(&schema, &form, Schema::latest_now()))
    }

    /// Whether the answers or the form can have changed since the application was submitted: it was
    /// corrected, or a publication moved it to another revision. What the reviewers answered in
    /// the fields for them only is no change to it.
    pub async fn has_changed_since_submitted(&self) -> laravel::Result<bool> {
        if self.submitted_repository_revision_id != Some(self.repository_revision_id) {
            return Ok(true);
        }

        ApplicationChangeset::query()
            .filter(ApplicationChangeset::application_id.eq(self.id))
            .filter(ApplicationChangeset::kind.is_in(ChangesetKind::CORRECTIONS))
            .filter(ApplicationChangeset::sequence.is_not_null())
            .exists()
            .await
    }

    /// Ends the review of the application with the decision, in the name of the user, for the
    /// reason given. A decision is only made on an application under review, and only an approval
    /// goes without a reason. None is while the reviewers have a field left to answer.
    pub async fn decide(
        &mut self,
        decision: Decision,
        reason: Option<&str>,
        user: &User,
        user_agent: &UserAgent,
    ) -> laravel::Result<()> {
        db::transaction(async |_| {
            let current = self.locked().await?;

            if !current.can_be_decided_on() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Only an application under review can be approved, rejected or dismissed."),
                ));
            }

            if current.lacks_review().await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!(
                        "An application can't be decided on until the reviewers have answered what they have to."
                    ),
                ));
            }

            // What is written is compared with the application as it is, not as it was read.
            *self = current;

            self.mark_decided(decision, reason, Some(user), user_agent, laravel::now().into())
                .await
        })
        .await
    }

    /// Ends the review of the application, which is locked and as it is now.
    async fn mark_decided(
        &mut self,
        decision: Decision,
        reason: Option<&str>,
        user: Option<&User>,
        user_agent: &UserAgent,
        decided_at: Timestamp,
    ) -> laravel::Result<()> {
        let from_state = self.state;

        update!(self {
            state: decision.state(),
            decided_at,
            decided_by_id: user.map(|user| user.id),
        })
        .await?;

        self.record_transition(from_state, reason, user, user_agent, decided_at)
            .await
    }

    pub fn can_be_reopened(&self) -> bool {
        matches!(
            self.state,
            ApplicationState::Approved | ApplicationState::Rejected | ApplicationState::Dismissed
        )
    }

    /// Takes back the decision made on an application, in the name of the user and for the reason
    /// given, and puts it under review again. The review is the one that was started before the
    /// decision. The application is pending again, so it moves to the revision that is published
    /// by now.
    pub async fn reopen_review(&mut self, reason: &str, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            // A publication waits here, and is waited for: it would miss an application that
            // becomes pending meanwhile. The repository is locked before the application, as a
            // publication does.
            let repository = self.repository_in_share().await?;
            let current = self.locked().await?;

            if !current.can_be_reopened() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Only an application that was approved, rejected or dismissed can be reopened."),
                ));
            }

            update!(self {
                state: ApplicationState::UnderReview,
                decided_at: None::<Timestamp>,
                decided_by_id: None::<Uuid>,
                repository_revision_id: repository.active_revision_id().await?,
            })
            .await?;

            self.record_transition(
                current.state,
                Some(reason),
                Some(user),
                user_agent,
                laravel::now().into(),
            )
            .await
        })
        .await
    }

    /// Whether the application went on by itself to the state, on its submission: see `OnSubmission`.
    pub async fn went_on_to(&self, state: ApplicationState) -> laravel::Result<bool> {
        self.transitions()
            .filter(ApplicationTransition::to_state.eq(state))
            .filter(ApplicationTransition::user_id.is_null())
            .exists()
            .await
    }

    /// Why the application is in the state it is in, once it was decided on: the reason given
    /// with the decision.
    pub async fn decision_reason(&self) -> laravel::Result<Option<String>> {
        if self.decided_at.is_none() {
            return Ok(None);
        }

        Ok(self
            .transitions()
            .filter(ApplicationTransition::to_state.eq(self.state))
            .order_by(ApplicationTransition::created_at.desc())
            .first()
            .await?
            .and_then(|transition| transition.reason))
    }

    /// The application as it is now, locked until the transaction ends. What changes its state
    /// waits here for whatever else is changing it, a publication that moves it to another
    /// revision included.
    async fn locked(&self) -> laravel::Result<Application> {
        Application::query()
            .filter(Application::id.eq(self.id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Adds to the log that the application left a state for the one it is in now. What changes
    /// its state calls it in the same transaction, with the application locked: every transition
    /// is in the log, in the order it was made. One that `ApplicationState::can_become` doesn't
    /// allow is refused, which undoes the change.
    async fn record_transition(
        &self,
        from_state: ApplicationState,
        reason: Option<&str>,
        user: Option<&User>,
        user_agent: &UserAgent,
        at: Timestamp,
    ) -> laravel::Result<()> {
        if !from_state.can_become(self.state) {
            return Err(laravel::abort_with(
                409,
                lang::get!("This application can't go from the state it is in to this one."),
            ));
        }

        create!(ApplicationTransition {
            application: self,
            from_state,
            to_state: self.state,
            reason,
            user_id: user.map(|user| user.id),
            repository_revision_id: self.repository_revision_id,
            user_agent: user_agent.as_str(),
            created_at: at,
        })
        .await?;

        Ok(())
    }
}

impl Invites for Application {
    type Invitation = ApplicationInvitation;

    fn already_member() -> String {
        lang::get!("This person is already an owner of the application.")
    }

    fn too_many_invited() -> String {
        lang::get!(
            "Too many invitations to the application are waiting for an answer. Cancel some, or wait for them to expire."
        )
    }

    async fn lock(&self) -> laravel::Result<()> {
        self.locked().await?;

        Ok(())
    }

    async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        self.is_owned_by(user).await
    }

    async fn enrol(&self, user: &User) -> laravel::Result<()> {
        create!(ApplicationOwnership {
            application: self,
            user
        })
        .await?;

        Ok(())
    }

    async fn record_invitation(&self, email: &str, inviter: &User) -> laravel::Result<()> {
        create!(ApplicationInvitation {
            application: self,
            email,
            expires_at: invitation::expiry(),
            invited_by: inviter,
        })
        .await?;

        Ok(())
    }

    async fn send_invitation(&self, email: &str, inviter: &User, invitee: Option<&User>) -> laravel::Result<()> {
        let repository = self.repository().await?;
        let organization = Organization::find_or_fail(repository.organization_id).await?;

        mail::to(invitation::recipient(email, invitee))
            .queue(InvitedToApplication::new(
                &repository,
                &organization,
                inviter,
                invitee.is_some(),
            )?)
            .await?;

        Ok(())
    }

    async fn invitations_to(&self, addresses: &[String]) -> laravel::Result<Vec<ApplicationInvitation>> {
        self.invitations()
            .filter(ApplicationInvitation::email.is_in(addresses.iter().cloned()))
            .get()
            .await
    }

    async fn count_waiting(&self) -> laravel::Result<u64> {
        self.invitations()
            .filter(ApplicationInvitation::expires_at.is_future())
            .filter(ApplicationInvitation::declined_at.is_null())
            .count()
            .await
    }
}

fn changed_meanwhile() -> laravel::Error {
    laravel::abort_with(
        409,
        lang::get!(
            "Another reviewer changed this application meanwhile, so nothing was done. Check its state before trying again."
        ),
    )
}

async fn schema_of(revision: Uuid) -> laravel::Result<Schema> {
    RepositoryRevision::query()
        .filter(RepositoryRevision::id.eq(revision))
        .value(RepositoryRevision::schema)
        .await?
        .or_abort(404)
}

/// A change of state of an application: from which state to which, when, by whom and from
/// where. The transitions of an application are its log, which is only ever added to.
#[model]
pub struct ApplicationTransition {
    pub id: Uuid,
    pub application_id: Uuid,
    pub from_state: ApplicationState,
    pub to_state: ApplicationState,
    /// None when no user made the transition: see `is_automatic`.
    pub user_id: Option<Uuid>,
    /// The revision the application answered at the time.
    pub repository_revision_id: Uuid,
    /// What the transition was made from: the browser of the user, or the name the application
    /// gives itself when it makes one on its own.
    pub user_agent: String,
    /// Why the reviewer made the transition: always given to reject, to dismiss and to take a
    /// decision back.
    pub reason: Option<String>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub repository_revision: BelongsTo<RepositoryRevision>,
}

impl ApplicationTransition {
    /// Whether the application went on by itself, as its repository has it do: see `OnSubmission`.
    /// A user who made a transition can't be deleted, so one without a user never had any.
    pub fn is_automatic(&self) -> bool {
        self.user_id.is_none()
    }
}

#[model]
pub struct ApplicationOwnership {
    pub id: Uuid,
    pub application_id: Uuid,
    pub user_id: Uuid,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

/// An invitation to own an application with the people who own it already, sent to an email
/// address.
#[model]
pub struct ApplicationInvitation {
    pub id: Uuid,
    pub application_id: Uuid,
    pub email: String,
    pub expires_at: Timestamp,
    pub declined_at: Option<Timestamp>,
    #[serde(skip)]
    pub invited_by_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub invited_by: BelongsTo<Option<User>>,
}

impl ApplicationInvitation {
    /// The invitations that expired long enough ago to be forgotten.
    pub fn is_stale() -> Condition {
        ApplicationInvitation::expires_at.lt(invitation::forgotten_before())
    }

    /// The invitations waiting for the user to answer them, sent to any of the addresses they
    /// confirmed. Anybody can add an address to their account: until they confirm it, what was
    /// sent to it isn't theirs to know of.
    pub fn waiting_for(user: &User) -> db::Builder<ApplicationInvitation> {
        ApplicationInvitation::query()
            .filter(ApplicationInvitation::email.is_in(UserEmail::confirmed_addresses_of(user)))
            .filter(ApplicationInvitation::expires_at.is_future())
            .filter(ApplicationInvitation::declined_at.is_null())
    }
}

impl Invitation for ApplicationInvitation {
    fn id(&self) -> Uuid {
        self.id
    }

    fn email(&self) -> &str {
        &self.email
    }

    fn expires_at(&self) -> Timestamp {
        self.expires_at
    }

    fn declined_at(&self) -> Option<Timestamp> {
        self.declined_at
    }

    async fn renew(mut self, inviter: &User) -> laravel::Result<()> {
        update!(self {
            expires_at: invitation::expiry(),
            declined_at: None::<Timestamp>,
            invited_by: inviter,
        })
        .await
    }

    async fn withdraw(self) -> laravel::Result<()> {
        self.delete().await
    }

    async fn decline(mut self) -> laravel::Result<()> {
        update!(self {
            declined_at: laravel::now()
        })
        .await
    }
}
