use std::collections::{HashMap, HashSet};

use laravel::db::{self, Condition};
use laravel::errors::Status;
use laravel::lang;
use laravel::model::{
    BelongsTo, BelongsToMany, Draft, Faker, HasMany, HasOne, Hooks, IntoCreate, create, factory, join_row, joined,
    model, update,
};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::task;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::console::Failures;
use crate::models::schema::{
    self, AggregateSchema, Audience, ChoiceOption, ChoiceOptions, NodeAttributes, NodeId, NodeKind, Position,
    RouteIssue, SchemaDiff, SchemaError, SchemaIssue,
};
use crate::models::{
    AccessGrant, Application, ApplicationOwnership, ApplicationState, FormOptions, Numbered, OptionSet, Organization,
    OrganizationMembership, RepositoryLabel, RepositoryPath, RepositoryPathState, RepositoryView, RoutingRule, Schema,
    ShortId, Team, TeamMembership, User, UserAgent,
};

/// A repository starts as a draft, is published, and then goes back and forth between closed and
/// published as it is closed and reopened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryState {
    Draft,
    Published,
    Closed,
}

impl RepositoryState {
    /// Whether a repository in this state may go to the other one: a draft is published, and what
    /// is published is closed and reopened from then on.
    pub fn can_become(self, other: RepositoryState) -> bool {
        use RepositoryState::{Closed, Draft, Published};

        matches!(
            (self, other),
            (Draft, Published) | (Published, Closed) | (Closed, Published)
        )
    }
}

/// What becomes of an application to a repository once it is submitted, without its reviewers. It
/// only counts as an application is submitted: see `Application::submit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OnSubmission {
    /// It stays submitted, and can be corrected until a reviewer starts to review it.
    Wait,
    /// It is put under review at once, so its owners can't correct it.
    StartReview,
    /// It is approved at once, unless its reviewers have a field to answer first.
    Approve,
}

#[model(hooks)]
pub struct Repository {
    pub id: Uuid,
    /// What people name it by.
    pub short_id: ShortId,
    pub organization_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    #[default]
    pub state: RepositoryState,
    /// When the repository was first published, or last reopened. Publishing the changes made
    /// to its form since leaves it.
    pub published_at: Option<Timestamp>,
    /// When the repository was last closed. Kept once it is reopened.
    pub closed_at: Option<Timestamp>,
    /// When the repository closes on its own, unless it is closed before. It takes no applications
    /// from then on, even before `close_due` gets to it. A closed one has none.
    pub closes_at: Option<Timestamp>,
    /// Whether the drafts started before the repository closed can still be submitted once it is.
    #[default]
    pub accepts_drafts_once_closed: bool,
    #[default]
    pub on_submission: OnSubmission,
    /// The team submitted applications go to unless a rule sends them to another: the first one
    /// assigned, until another is made the default. A repository has none until a team is assigned
    /// to it.
    pub default_team_id: Option<Uuid>,
    /// The repository it was duplicated from, until that one is deleted.
    pub original_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to_many]
    pub teams: BelongsToMany<Team, TeamAssignment>,
    #[belongs_to]
    pub default_team: BelongsTo<Option<Team>>,
    #[belongs_to]
    pub original: BelongsTo<Option<Repository>>,
    #[has_many]
    pub revisions: HasMany<RepositoryRevision>,
    /// The revision being prepared, which the next publication makes the active one.
    #[has_one(filter = RepositoryRevision::published_at.is_null())]
    pub draft_revision: HasOne<RepositoryRevision>,
    /// The last revision to have been published. A repository that was never published has none.
    #[has_one(latest_of_many = RepositoryRevision::published_at)]
    pub published_revision: HasOne<Option<RepositoryRevision>>,
    #[has_many]
    pub applications: HasMany<Application>,
    /// The paths start links reach the repository by: its main one and, once it is published, its
    /// alternatives.
    #[has_many]
    pub paths: HasMany<RepositoryPath>,
    /// What its reviewers mark its applications with.
    #[has_many]
    pub labels: HasMany<RepositoryLabel>,
    /// How each of its reviewers set up the table of its applications.
    #[has_many]
    pub views: HasMany<RepositoryView>,
    /// Each change of its state since it was created, as it was made.
    #[has_many]
    pub transitions: HasMany<RepositoryTransition>,
    /// The options of the choices of its form that have more than a schema lists, and the
    /// imports waiting for a choice to take them.
    #[has_many]
    pub option_sets: HasMany<OptionSet>,
}

/// What the assignment of a team to a repository says of it.
#[join_row(table = "repository_team")]
pub struct TeamAssignment {
    /// The organization of both.
    pub organization_id: Uuid,
    /// Where the condition comes among those of the other teams, from 0. There is one when there is
    /// the other.
    pub routing_position: Option<i32>,
    /// What sends applications to the team: see `RoutingRule`.
    pub routing_condition: Option<schema::Condition>,
}

impl Hooks for Repository {
    async fn creating(repository: &mut Draft<Self>) -> laravel::Result<()> {
        repository.set(Repository::short_id, ShortId::next(Numbered::Repositories).await?);

        Ok(())
    }
}

impl Repository {
    pub const MAX_PER_ORGANIZATION: u64 = 500;

    /// The repositories assigned to at least one of the user's teams.
    pub fn with_member(user: &User) -> db::Builder<Repository> {
        Repository::query().has_where(
            Repository::teams,
            Team::memberships.exists_where(TeamMembership::user_id.eq(user.id)),
        )
    }

    /// The repositories of the organizations the user belongs to, which they manage.
    pub fn managed_by(user: &User) -> db::Builder<Repository> {
        Repository::query().has_where(
            Repository::organization,
            Organization::memberships.exists_where(OrganizationMembership::user_id.eq(user.id)),
        )
    }

    /// The repositories the user owns an application of.
    pub fn applied_to_by(user: &User) -> db::Builder<Repository> {
        Repository::query().has_where(
            Repository::applications,
            Application::ownerships.exists_where(ApplicationOwnership::user_id.eq(user.id)),
        )
    }

    pub async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        Repository::with_member(user)
            .filter(Repository::id.eq(self.id))
            .exists()
            .await
    }

    pub fn can_be_closed(&self) -> bool {
        self.state == RepositoryState::Published
    }

    pub fn can_be_deleted(&self) -> bool {
        self.state != RepositoryState::Published
    }

    /// Once it is no longer a draft, a repository always keeps someone to review its
    /// applications: a default team with at least one member.
    pub fn needs_reviewers(&self) -> bool {
        self.state != RepositoryState::Draft
    }

    pub async fn has_reviewers(&self) -> laravel::Result<bool> {
        match self.default_team_id {
            Some(team) => {
                Team::query()
                    .filter(Team::id.eq(team))
                    .has(Team::memberships)
                    .exists()
                    .await
            }
            None => Ok(false),
        }
    }

    pub fn is_default_team(&self, team: &Team) -> bool {
        self.default_team_id == Some(team.id)
    }

    /// The teams a reviewer can move the application to: those that have someone to review it, but for
    /// the one it is with.
    pub fn teams_to_hand_over_to(&self, application: &Application) -> db::Builder<Team> {
        self.teams()
            .query()
            .has(Team::memberships)
            .filter(Team::id.is_not_in(application.team_id))
    }

    /// The repositories that rely on the team, which must keep a member: those it is the default
    /// team of, that have a rule that sends applications to it, or that have some with it which
    /// await a decision, once they are no longer drafts.
    pub fn relying_on(team: &Team) -> db::Builder<Repository> {
        let has_rule =
            Repository::teams.exists_where(Team::id.eq(team.id) & TeamAssignment::routing_condition.is_not_null());
        let has_pending = Repository::applications
            .exists_where(Application::team_id.eq(team.id) & Application::state.is_in(ApplicationState::PENDING));

        Repository::query()
            .filter(Repository::default_team_id.eq(team.id) | has_rule | has_pending)
            .filter(Repository::state.ne(RepositoryState::Draft))
    }

    /// Whether applications can be started. A draft takes them like a published repository does,
    /// whenever it is to close; a closed one takes none, nor does one whose closing time has passed.
    pub fn accepts_applications(&self) -> bool {
        match self.state {
            RepositoryState::Draft => true,
            RepositoryState::Published => !self.closing_time_has_passed(),
            RepositoryState::Closed => false,
        }
    }

    /// Whether its applications are only tests, which its own people make to try a draft out: see
    /// `RepositoryPolicy::apply`. They are deleted once it is published, or along with it.
    pub fn takes_tests(&self) -> bool {
        self.state == RepositoryState::Draft
    }

    pub async fn tests_count(&self) -> laravel::Result<u64> {
        match self.takes_tests() {
            true => self.applications().count().await,
            false => Ok(0),
        }
    }

    pub fn closing_time_has_passed(&self) -> bool {
        self.closes_at
            .is_some_and(|closes_at| closes_at <= laravel::now().timestamp())
    }

    /// Until when the applications that were started can be submitted, when that is known.
    pub fn submission_deadline(&self) -> Option<Timestamp> {
        self.closes_at.filter(|_| !self.accepts_drafts_once_closed)
    }

    /// The repositories whose closing time has passed, and which are still to be closed.
    fn is_due_to_close() -> Condition {
        Repository::state.eq(RepositoryState::Published) & Repository::closes_at.le(laravel::now().timestamp())
    }

    /// Whether the applications that were started can be submitted. Those a closed repository has
    /// were all started before it closed.
    pub fn accepts_submissions(&self) -> bool {
        self.accepts_applications() || self.accepts_drafts_once_closed
    }

    /// Whether the owners of an application can correct it once it is submitted, until its review
    /// starts.
    pub fn allows_corrections(&self) -> bool {
        self.on_submission == OnSubmission::Wait
    }

    /// Whether it has applications that are more than tests, which keep it from being deleted.
    pub async fn has_applications_to_keep(&self) -> laravel::Result<bool> {
        Ok(!self.takes_tests() && self.applications().exists().await?)
    }

    pub async fn has_team(&self, team: &Team) -> laravel::Result<bool> {
        self.teams().query().filter(Team::id.eq(team.id)).exists().await
    }

    /// Whether applications to the repository were submitted to the team, which then has to stay
    /// assigned to it.
    pub async fn has_applications_for(&self, team: &Team) -> laravel::Result<bool> {
        self.applications()
            .filter(Application::team_id.eq(team.id))
            .exists()
            .await
    }

    /// The revision new applications are made to: the published one, or the draft until there is
    /// one. Only its id is read, as a revision comes with the schema of a whole form.
    pub async fn active_revision_id(&self) -> laravel::Result<Uuid> {
        match self.published_revision().value(RepositoryRevision::id).await? {
            Some(published) => Ok(published),
            None => self.draft_revision().value(RepositoryRevision::id).await?.or_abort(404),
        }
    }

    /// The form new applications answer: see `active_revision_id`.
    pub async fn active_schema(&self) -> laravel::Result<Schema> {
        match self.published_revision().value(RepositoryRevision::schema).await? {
            Some(published) => Ok(published),
            None => self
                .draft_revision()
                .value(RepositoryRevision::schema)
                .await?
                .or_abort(404),
        }
    }

    /// The path of the repository's start link: its canonical path, or its draft one until it is
    /// published.
    pub async fn path(&self) -> laravel::Result<RepositoryPath> {
        self.paths()
            .filter(RepositoryPath::state.is_in([RepositoryPathState::Draft, RepositoryPathState::Canonical]))
            .first_or_fail()
            .await
    }

    /// Changes the path of a draft, which no link is expected to lead to yet. The slug it had is
    /// free again, unless it is a path the organization had released: that one is released again.
    pub async fn change_draft_path(&self, slug: &str) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.locked().await?;

            let draft = self
                .paths()
                .filter(RepositoryPath::state.eq(RepositoryPathState::Draft))
                .first()
                .await?;

            let Some(draft) = draft else {
                return Err(laravel::abort_with(
                    409,
                    lang::get!(
                        "The path of a repository that has been published can't be changed. Add another path instead."
                    ),
                ));
            };

            if draft.slug != slug {
                draft.let_go().await?;
                RepositoryPath::attach(self, slug, RepositoryPathState::Draft).await?;
            }

            Ok(())
        })
        .await
    }

    /// Adds an alternative path. A draft has none: its only path is changed instead.
    pub async fn add_path(&self, slug: &str) -> laravel::Result<RepositoryPath> {
        db::transaction(async |_| {
            if self.locked().await?.state == RepositoryState::Draft {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A draft repository has a single path, which is changed along with its details."),
                ));
            }

            RepositoryPath::attach(self, slug, RepositoryPathState::Active).await
        })
        .await
    }

    /// Makes an alternative path the canonical one, which becomes an alternative in its place.
    pub async fn promote(&self, path: &RepositoryPath) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.locked().await?;

            let mut path = self.alternative(path).await?;
            let mut canonical = self
                .paths()
                .filter(RepositoryPath::state.eq(RepositoryPathState::Canonical))
                .first_or_fail()
                .await?;

            // In this order: a repository can't have two canonical paths, even for a moment.
            update!(canonical {
                state: RepositoryPathState::Active
            })
            .await?;
            update!(path {
                state: RepositoryPathState::Canonical
            })
            .await?;

            Ok(())
        })
        .await
    }

    /// Releases an alternative path. It leads nowhere from then on and stays with the organization,
    /// whose repositories can take it back.
    pub async fn release(&self, path: &RepositoryPath) -> laravel::Result<()> {
        db::transaction(async |_| {
            self.locked().await?;

            self.alternative(path).await?.let_go().await
        })
        .await
    }

    /// The path as it is now, provided it is still one of the repository's alternatives: its main
    /// path can be neither promoted nor released.
    async fn alternative(&self, path: &RepositoryPath) -> laravel::Result<RepositoryPath> {
        let path = self.paths().filter(RepositoryPath::id.eq(path.id)).first().await?;

        match path {
            Some(path) if path.is_alternative() => Ok(path),
            _ => Err(laravel::abort_with(
                409,
                lang::get!("Only an alternative path of the repository can be released or made its canonical path."),
            )),
        }
    }

    /// Deletes the repository. The paths that were published stay with the organization,
    /// released, while a draft's path that never was goes with it, as do its test applications. One
    /// that was published, or applied to, since it was read is refused.
    pub async fn delete_and_release_paths(self) -> laravel::Result<()> {
        db::transaction(async |_| {
            let current = self.locked().await?;

            if current.has_applications_to_keep().await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A repository that has applications can't be deleted."),
                ));
            }

            if !current.can_be_deleted() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A published repository can't be deleted. Close it first."),
                ));
            }

            if current.takes_tests() {
                self.delete_tests().await?;
            }

            for path in self.paths().get().await? {
                path.let_go().await?;
            }

            self.delete().await
        })
        .await
    }

    /// The repository as it is now, locked until the transaction ends. What changes a repository's
    /// state, teams or paths waits here for whatever else is changing them.
    pub async fn locked(&self) -> laravel::Result<Repository> {
        Repository::query()
            .filter(Repository::id.eq(self.id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// What publishing the repository would change of its form, and what stands in the way.
    pub async fn publication(&self) -> laravel::Result<Publication> {
        let draft = self.draft_revision().first_or_fail().await?;
        let (routing_issues, teams_without_members) = self.routing_against(&draft.schema).await?;

        Ok(Publication {
            version: Publication::version_of(self.state, &draft)?,
            changes: self.changes_in(&draft).await?,
            issues: draft.issues().await?,
            routing_issues,
            has_reviewers: self.has_reviewers().await?,
            teams_without_members,
            closing_time_has_passed: self.closing_time_has_passed(),
            state: self.state,
        })
    }

    /// What is wrong with the rules once they have followed the form to the schema, and which of the
    /// teams they send applications to have nobody to review them.
    async fn routing_against(&self, schema: &Schema) -> laravel::Result<(Vec<RoutingIssue>, Vec<NamedTeam>)> {
        let rules = self.rules_settled(&self.active_schema().await?, schema).await?;
        let issues = RoutingRule::issues(&rules, schema).await?;
        let staffed = Team::query()
            .filter(Team::id.is_in(rules.iter().map(|rule| rule.team.id)))
            .has(Team::memberships)
            .pluck(Team::id)
            .await?;

        let routing_issues = rules
            .iter()
            .zip(issues)
            .filter_map(|(rule, issue)| {
                Some(RoutingIssue {
                    team: NamedTeam::of(&rule.team),
                    issue: issue?,
                })
            })
            .collect();
        let without_members = rules
            .iter()
            .filter(|rule| !staffed.contains(&rule.team.id))
            .map(|rule| NamedTeam::of(&rule.team))
            .collect();

        Ok((routing_issues, without_members))
    }

    /// Whether publishing the repository would change its form, without what stands in the way,
    /// which takes longer to find: see `RepositoryRevision::issues`.
    pub async fn has_changes(&self) -> laravel::Result<bool> {
        let draft = self.draft_revision().first_or_fail().await?;

        Ok(!self.changes_in(&draft).await?.is_empty())
    }

    /// What the draft changes of the form that is published, or of no form until there is one.
    async fn changes_in(&self, draft: &RepositoryRevision) -> laravel::Result<SchemaDiff> {
        let published = self.published_revision().value(RepositoryRevision::schema).await?;
        let published = published.unwrap_or_default();

        // A draft that is as the form was published, which it is until it is changed, has
        // nothing to tell: the two are not gone through node by node to find as much.
        match published == draft.schema {
            true => Ok(SchemaDiff::default()),
            false => published.diff_with_option_sets(&draft.schema).await,
        }
    }

    /// Whether the form was ever published, and so has changes to look back on.
    pub fn has_history(&self) -> bool {
        self.state != RepositoryState::Draft
    }

    /// What each publication changed of the form, the latest first: its published revisions, each
    /// set against the one before it, and the first against no form at all. The draft is not
    /// part of it. Each comes with the closures and reopenings of the repository it was the
    /// published revision for.
    pub async fn history(&self) -> laravel::Result<Vec<PublishedChanges>> {
        let revisions = self
            .revisions()
            .filter(RepositoryRevision::published_at.is_not_null())
            .order_by(RepositoryRevision::published_at)
            .get()
            .await?;

        // The first publication of a repository is its first revision, which the history has already.
        let transitions = self
            .transitions()
            .filter(RepositoryTransition::from_state.ne(RepositoryState::Draft))
            .order_by(RepositoryTransition::created_at)
            .get()
            .await?;

        let mut state_changes: HashMap<Uuid, Vec<StateChange>> = HashMap::new();

        for transition in transitions {
            state_changes
                .entry(transition.repository_revision_id)
                .or_default()
                .push(StateChange {
                    state: transition.to_state,
                    at: transition.created_at,
                });
        }

        let mut history = Vec::with_capacity(revisions.len());
        let mut before = Schema::default();

        for revision in revisions {
            let Some(published_at) = revision.published_at else {
                continue;
            };

            history.push(PublishedChanges {
                number: history.len() + 1,
                published_at,
                changes: before.diff_with_option_sets(&revision.schema).await?,
                state_changes: state_changes.remove(&revision.id).unwrap_or_default(),
            });
            before = revision.schema;
        }

        history.reverse();

        Ok(history)
    }

    /// The forms the repository's applications answer, as one. A pending application answers the
    /// revision that is published and a decided one the revision that was when it was decided, or
    /// the draft of a repository that never was published: the changes being prepared to a
    /// published form are no part of it.
    pub async fn aggregate_schema(&self) -> laravel::Result<AggregateSchema> {
        let mut schemas = self
            .revisions()
            .filter(RepositoryRevision::published_at.is_not_null())
            .order_by(RepositoryRevision::published_at)
            .pluck(RepositoryRevision::schema)
            .await?;

        if schemas.is_empty() {
            schemas = self.draft_revision().pluck(RepositoryRevision::schema).await?;
        }

        Ok(AggregateSchema::of(&schemas))
    }

    /// Publishes a draft, the changes made to the form of a published repository, or reopens a
    /// closed one. Its draft revision becomes the active one and a new draft takes its place,
    /// which starts from the schema that was published. The applications that are pending move
    /// to the revision that is published, but for those made to a draft: they were tests, and are
    /// deleted, whatever their state. A draft's path becomes its canonical one. A closed
    /// repository whose form has no changes reopens on the revision it had, and publishes none.
    pub async fn publish(&mut self, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        self.publish_when(None, user, user_agent).await
    }

    /// Publishes like `publish` does, as long as the publication is still the one that was
    /// confirmed: see `Publication::version`.
    pub async fn publish_as_confirmed(
        &mut self,
        version: &str,
        user: &User,
        user_agent: &UserAgent,
    ) -> laravel::Result<()> {
        self.publish_when(Some(version), user, user_agent).await
    }

    async fn publish_when(
        &mut self,
        confirmed: Option<&str>,
        user: &User,
        user_agent: &UserAgent,
    ) -> laravel::Result<()> {
        db::transaction(async |_| {
            // Publications of the same repository wait for each other here, so two at once can't
            // publish two revisions. So does whatever would change its form or take its reviewers
            // away meanwhile.
            let current = self.locked().await?;
            // What is written below is compared with the repository as it is, not as it was read.
            *self = current.clone();
            let publication = current.publication().await?;

            if confirmed.is_some_and(|version| version != publication.version) {
                return Err(PublicationChanged.into());
            }

            if let Some(refusal) = publication.refusal() {
                return Err(laravel::abort_with(409, refusal));
            }

            let published_at: Timestamp = laravel::now().into();

            if current.takes_tests() {
                self.delete_tests().await?;
            }

            self.publish_draft_path().await?;

            let published = match current.state {
                // Reopened as it was closed, a repository keeps the revision it had: there is
                // nothing to publish, and its pending applications answer that revision already.
                RepositoryState::Closed if publication.changes.is_empty() => current.active_revision_id().await?,
                _ => {
                    let before = current.active_schema().await?;
                    let published = self.publish_draft_revision(published_at).await?;
                    self.settle_rules(&before, &current.active_schema().await?).await?;
                    self.move_pending_applications_to(published).await?;

                    published
                }
            };

            // A repository whose changes are published stays published since when it was.
            if current.state != RepositoryState::Published {
                update!(self {
                    state: RepositoryState::Published,
                    published_at,
                })
                .await?;

                self.record_transition(current.state, published, Some(user), user_agent, published_at)
                    .await?;
            }

            Ok(())
        })
        .await
    }

    /// Closes a published repository, in the name of the user. It takes no applications until it
    /// is reopened.
    pub async fn close(&mut self, user: &User, user_agent: &UserAgent) -> laravel::Result<()> {
        db::transaction(async |_| {
            // Closures of the same repository wait for each other here, and for a publication, so
            // that it is closed once and from the state it is in.
            let current = self.locked().await?;

            if !current.can_be_closed() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("Only a published repository can be closed."),
                ));
            }

            // What is written is compared with the repository as it is, not as it was read.
            *self = current;

            self.mark_closed(laravel::now().into(), Some(user), user_agent).await
        })
        .await
    }

    /// Closes the published repositories whose closing time has passed, in nobody's name.
    pub async fn close_due() -> laravel::Result<()> {
        let due = Repository::query()
            .filter(Repository::is_due_to_close())
            .pluck(Repository::id)
            .await?;
        let mut failures = Failures::default();

        for id in due {
            let closed = db::transaction(async |_| {
                // It may have been closed, or its closing time changed, since the others were looked for.
                let repository = Repository::query()
                    .filter(Repository::id.eq(id) & Repository::is_due_to_close())
                    .lock_for_update()
                    .first()
                    .await?;

                let Some((mut repository, closes_at)) = repository.and_then(|due| due.closes_at.map(|at| (due, at)))
                else {
                    return Ok(());
                };

                // Closed as of its closing time, from which it took no applications, however late this is.
                repository
                    .mark_closed(closes_at, None, &UserAgent::new("hanaper (schedule)"))
                    .await
            })
            .await;

            failures.keep(closed.with_context(|| format!("the repository `{id}` can't be closed")));
        }

        failures.into_result()
    }

    /// Closes the repository, which is locked and as it is now.
    async fn mark_closed(
        &mut self,
        closed_at: Timestamp,
        user: Option<&User>,
        user_agent: &UserAgent,
    ) -> laravel::Result<()> {
        let from_state = self.state;
        let published = self.active_revision_id().await?;

        update!(self {
            state: RepositoryState::Closed,
            closed_at,
            closes_at: None::<Timestamp>,
        })
        .await?;

        self.record_transition(from_state, published, user, user_agent, closed_at)
            .await
    }

    /// Changes when the repository closes on its own, if it does, and what becomes of its drafts
    /// once it is closed. The latter can still be changed by then.
    pub async fn set_closing(
        &self,
        closes_at: Option<Timestamp>,
        accepts_drafts_once_closed: bool,
    ) -> laravel::Result<()> {
        db::transaction(async |_| {
            let mut current = self.locked().await?;

            if current.accepts_applications() {
                update!(current { closes_at }).await?;
            } else if closes_at.is_some() {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This repository is closed already. Reopen it to set another closing time."),
                ));
            }

            update!(current {
                accepts_drafts_once_closed
            })
            .await?;

            Ok(())
        })
        .await
    }

    /// Changes what becomes of the applications submitted from now on. Those that were submitted
    /// already stay as they are.
    pub async fn set_on_submission(&self, on_submission: OnSubmission) -> laravel::Result<()> {
        db::transaction(async |_| {
            // A submission waits here, and is waited for: it goes by what is set as it is made.
            let mut current = self.locked().await?;

            update!(current { on_submission }).await
        })
        .await
    }

    /// Adds to the log that the repository left a state for the one it is in now, with the
    /// revision that is published by then. What changes its state calls it in the same
    /// transaction, with the repository locked: every transition is in the log, in the order it
    /// was made. One that `RepositoryState::can_become` doesn't allow is refused, which undoes the
    /// change.
    async fn record_transition(
        &self,
        from_state: RepositoryState,
        published: Uuid,
        user: Option<&User>,
        user_agent: &UserAgent,
        at: Timestamp,
    ) -> laravel::Result<()> {
        if !from_state.can_become(self.state) {
            return Err(laravel::abort_with(
                409,
                lang::get!("This repository can't go from the state it is in to this one."),
            ));
        }

        create!(RepositoryTransition {
            repository: self,
            from_state,
            to_state: self.state,
            user_id: user.map(|user| user.id),
            repository_revision_id: published,
            user_agent: user_agent.as_str(),
            created_at: at,
        })
        .await?;

        Ok(())
    }

    /// Changes the schema of the draft revision. Changes wait for each other here, and for a
    /// publication, so none is made to a schema as it is published.
    pub async fn edit_schema<T>(&self, edit: impl FnOnce(&mut Schema) -> Result<T, SchemaError>) -> laravel::Result<T> {
        db::transaction(async |_| {
            self.locked().await?;

            self.edit_draft(edit).await
        })
        .await
    }

    /// Changes the schema like `edit_schema` does, for a change that takes the published schema:
    /// it holds a node that was published to what it may become. Only such a change reads it.
    pub async fn edit_schema_against_published<T>(
        &self,
        edit: impl FnOnce(&mut Schema, Option<&Schema>) -> Result<T, SchemaError>,
    ) -> laravel::Result<T> {
        db::transaction(async |_| {
            // Taken first, so the schema that is read is still the published one when the draft changes.
            self.locked().await?;

            let published = self.published_revision().value(RepositoryRevision::schema).await?;

            self.edit_draft(|schema| edit(schema, published.as_ref())).await
        })
        .await
    }

    /// Changes the schema like `edit_schema_against_published` does, for a change that adds a
    /// node or replaces the attributes of one, and returns the nodes it left with a condition to
    /// complete. `seen` is the one that is changed, unless the change adds it, with how many times
    /// it had been when its form was opened: see `Schema::check_edits`. `options` is what its form
    /// says of its options, for a choice: the change is given those the choice goes by from then
    /// on, as `FormOptions::settle` tells them. The conditions the change leaves are held to the
    /// option sets they name: see `Schema::forget_set_options`.
    pub async fn edit_node(
        &self,
        seen: Option<(&NodeId, u32)>,
        options: Option<FormOptions>,
        edit: impl FnOnce(&mut Schema, Option<&Schema>, Option<ChoiceOptions>) -> Result<Vec<NodeId>, SchemaError>,
    ) -> laravel::Result<Vec<NodeId>> {
        db::transaction(async |_| {
            self.locked().await?;

            let published = self.published_revision().value(RepositoryRevision::schema).await?;
            let draft = self.draft_revision().first_or_fail().await?;
            let mut schema = draft.schema.clone();

            // Ahead of the options, which a form that is out of date may have wrong for that alone.
            if let Some((node, edits)) = seen {
                schema.check_edits(node, edits)?;
            }

            let node = seen.map(|(node, _)| node);
            let options = match options {
                Some(options) => Some(options.settle(self, &mut schema, published.as_ref(), node).await?),
                None => None,
            };

            let mut incomplete = edit(&mut schema, published.as_ref(), options)?;

            let gone = OptionSet::missing(schema.set_options_named()).await?;

            for node in schema.forget_set_options(&gone) {
                if !incomplete.contains(&node) {
                    incomplete.push(node);
                }
            }

            self.save_draft(draft, schema).await?;

            Ok(incomplete)
        })
        .await
    }

    /// What the choice of the draft that fills in this one has for it that names none of its
    /// options, with the label of that choice. Picking an option that has such a cell leaves this
    /// choice alone. None for a node that isn't a choice of a single option, or that none fills in.
    pub async fn unnamed_for(&self, choice: &NodeId) -> laravel::Result<Option<(String, HashSet<String>)>> {
        let draft = self.draft_revision().first_or_fail().await?;
        let schema = &draft.schema;
        let Some(NodeKind::Choice { options, .. }) = schema.node(choice).map(|node| &node.attributes.kind) else {
            return Ok(None);
        };
        let mut nodes = schema.placed().into_iter().map(|place| place.node);
        let filling = nodes.find(|node| node.fills().iter().any(|fill| fill.node == *choice));
        let Some((filling, theirs)) = filling.and_then(|node| Some((node, node.attributes.kind.options()?))) else {
            return Ok(None);
        };

        let mut cells: HashSet<String> = OptionSet::cells_for(theirs, choice).await?.into_iter().collect();
        let named = OptionSet::naming(options, cells.iter().map(String::as_str)).await?;
        cells.retain(|cell| !named.contains(cell.trim()));

        Ok(Some((filling.attributes.label.clone(), cells)))
    }

    /// The options a choice of the draft goes by, wherever they are kept: those it has or, once
    /// it has none, those it was published with.
    pub async fn options_of(&self, choice: &NodeId) -> laravel::Result<Vec<ChoiceOption>> {
        let published = self.published_revision().value(RepositoryRevision::schema).await?;
        let draft = self.draft_revision().first_or_fail().await?;

        match draft.schema.options_of(choice, published.as_ref()) {
            Some(options) => OptionSet::options_of(options).await,
            None => Ok(Vec::new()),
        }
    }

    /// Changes the schema of the draft revision, with the repository locked.
    async fn edit_draft<T>(&self, edit: impl FnOnce(&mut Schema) -> Result<T, SchemaError>) -> laravel::Result<T> {
        let draft = self.draft_revision().first_or_fail().await?;
        let mut schema = draft.schema.clone();
        let outcome = edit(&mut schema)?;

        self.save_draft(draft, schema).await?;

        Ok(outcome)
    }

    /// Gives the draft revision the schema, and takes back what it alone had of the option sets
    /// it named until then and no longer does. What a published revision names is kept with it.
    async fn save_draft(&self, mut draft: RepositoryRevision, schema: Schema) -> laravel::Result<()> {
        let sets = |schema: &Schema| schema.option_sets().into_iter().map(|set| set.option_set_id);
        let named: HashSet<Uuid> = sets(&schema).collect();
        let left: Vec<Uuid> = sets(&draft.schema).filter(|set| !named.contains(set)).collect();

        if self.answers_draft().await? {
            self.settle_rules(&draft.schema, &schema).await?;
        }

        update!(draft { schema }).await?;

        OptionSet::leave(left).await
    }

    /// Assigns the team to the repository, unless it already is. The first team assigned becomes
    /// its default one.
    pub async fn assign(&self, team: &Team) -> laravel::Result<()> {
        db::transaction(async |_| {
            let mut current = self.locked().await?;

            // Deleting the team waits here, or is waited for and may have left nothing to assign.
            let team_exists = Team::query()
                .filter(Team::id.eq(team.id))
                .shared_lock()
                .first()
                .await?
                .is_some();

            if !team_exists {
                return Err(laravel::abort_with(409, lang::get!("This team no longer exists.")));
            }

            if current.has_team(team).await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This team is already assigned to the repository."),
                ));
            }

            // The database refuses a team of another organization.
            let assignment = joined!(TeamAssignment {
                organization_id: self.organization_id
            });
            self.teams().attach((team, assignment)).await?;

            if current.default_team_id.is_none() {
                update!(current { default_team: team }).await?;
            }

            Ok(())
        })
        .await
    }

    /// Makes the team, one of the repository's, the one submitted applications go to. Once the
    /// repository is no longer a draft, the team needs a member to review them.
    pub async fn make_default(&self, team: &Team) -> laravel::Result<()> {
        db::transaction(async |_| {
            let mut current = self.locked().await?;

            if !current.has_team(team).await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This team is no longer assigned to the repository."),
                ));
            }

            // Removing the team's last member waits here, or is waited for.
            team.locked().await?;

            if current.needs_reviewers() && !team.memberships().exists().await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A repository that is no longer a draft needs a default team with at least one member."),
                ));
            }

            update!(current { default_team: team }).await?;

            Ok(())
        })
        .await
    }

    /// Stops the team from being assigned to the repository, as long as it is not the default
    /// one and has none of its applications.
    pub async fn unassign(&self, team: &Team) -> laravel::Result<()> {
        db::transaction(async |_| {
            let current = self.locked().await?;

            if current.is_default_team(team) {
                return Err(laravel::abort_with(
                    409,
                    lang::get!(
                        "The default team can't be removed from the repository. Make another team the default first."
                    ),
                ));
            }

            if current.has_applications_for(team).await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A team that has applications assigned to it can't be removed from the repository."),
                ));
            }

            self.teams().detach(team).await?;
            // Its rule goes with it, and the others close ranks.
            self.save_rules(&self.rules_in_order().await?).await?;

            AccessGrant::forget_unreviewed(self).await
        })
        .await
    }

    /// Freezes the draft path as the canonical one. A repository that is being reopened has no
    /// draft path left.
    async fn publish_draft_path(&self) -> laravel::Result<()> {
        let draft = self
            .paths()
            .filter(RepositoryPath::state.eq(RepositoryPathState::Draft))
            .first()
            .await?;

        if let Some(mut draft) = draft {
            update!(draft {
                state: RepositoryPathState::Canonical,
                published: true,
            })
            .await?;
        }

        Ok(())
    }

    /// Publishes the draft revision, and tells which one it was.
    async fn publish_draft_revision(&self, published_at: Timestamp) -> laravel::Result<Uuid> {
        let mut draft = self.draft_revision().first_or_fail().await?;
        let mut schema = draft.schema.clone();
        schema.record_first_units();

        // The draft has to be published before its successor is created: a repository can't have two.
        update!(draft {
            published_at,
            schema: schema.clone(),
        })
        .await?;

        OptionSet::freeze(schema.option_sets()).await?;

        create!(RepositoryRevision {
            repository: self,
            schema
        })
        .await?;

        Ok(draft.id)
    }

    /// Deletes the applications made to the draft, with the repository locked: none is started or
    /// submitted meanwhile.
    async fn delete_tests(&self) -> laravel::Result<()> {
        // Whatever else is being done to one is waited for.
        let tests = self
            .applications()
            .order_by(Application::id)
            .lock_for_update()
            .get()
            .await?;

        for test in tests {
            test.discard().await?;
        }

        Ok(())
    }

    /// Has the applications that still await a decision answer the revision, which was just
    /// published. Those that were decided on keep the revision they answered.
    async fn move_pending_applications_to(&self, revision: Uuid) -> laravel::Result<()> {
        let pending = self
            .applications()
            .filter(Application::state.is_in(ApplicationState::PENDING))
            .filter(Application::repository_revision_id.ne(revision));

        update!(pending {
            repository_revision_id: revision
        })
        .await?;

        Ok(())
    }
}

#[factory(Repository)]
pub struct RepositoryFactory;

impl RepositoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Repository> {
        create!(Repository {
            organization: Organization::factory(),
            name: fake.company(),
            description: fake.sentence(),
        })
    }

    pub fn published(self) -> Self {
        self.state(|repository, _| {
            repository
                .state(RepositoryState::Published)
                .published_at(laravel::now())
        })
        .with_published_revision()
    }

    pub fn closed(self) -> Self {
        self.state(|repository, _| {
            repository
                .state(RepositoryState::Closed)
                .published_at(laravel::now().minus(1.day()))
                .closed_at(laravel::now())
        })
        .with_published_revision()
    }

    fn with_published_revision(self) -> Self {
        self.after_creating(|repository| async move {
            let published_at = repository.published_at.expect("the state dates the publication");

            repository.publish_draft_path().await?;
            let published = repository.publish_draft_revision(published_at).await?;

            // The transitions that lead to the state, which nobody made.
            let mut transitions = vec![(RepositoryState::Draft, RepositoryState::Published, published_at)];

            if let Some(closed_at) = repository.closed_at {
                transitions.push((RepositoryState::Published, RepositoryState::Closed, closed_at));
            }

            for (from_state, to_state, created_at) in transitions {
                create!(RepositoryTransition {
                    repository_id: repository.id,
                    from_state,
                    to_state,
                    repository_revision_id: published,
                    user_agent: "hanaper (factory)",
                    created_at,
                })
                .await?;
            }

            Ok(())
        })
        .with_reviewers()
    }

    fn add_page(schema: &mut Schema) -> Result<NodeId, SchemaError> {
        schema.add_node(Self::node("Page", NodeKind::Page), Position::default())
    }

    fn node(label: &str, kind: NodeKind) -> NodeAttributes {
        NodeAttributes {
            label: label.to_owned(),
            description: None,
            audience: Audience::Everyone,
            read_only: false,
            condition: None,
            kind,
        }
    }

    /// Gives the form a page, for a test to put fields on.
    pub fn with_page(self) -> Self {
        self.after_creating(|repository| async move {
            repository.edit_schema(Self::add_page).await?;

            Ok(())
        })
    }

    /// Gives the form a page with a field, which a repository needs to be published.
    pub fn with_form(self) -> Self {
        self.after_creating(|repository| async move {
            let name = Self::node(
                "Name",
                NodeKind::Text {
                    required: true,
                    max_length: None,
                },
            );

            repository
                .edit_schema(|schema| {
                    let on_page = Position {
                        parent: Some(Self::add_page(schema)?),
                        after: None,
                    };

                    schema.add_node(name, on_page)
                })
                .await?;

            Ok(())
        })
    }

    /// Assigns a team that has a member, which a repository needs to leave the draft state.
    pub fn with_reviewers(self) -> Self {
        self.after_creating(|repository| async move {
            let team = create!(Team::factory() {
                organization_id: repository.organization_id
            })
            .await?;

            create!(TeamMembership::factory() { team: &team }).await?;

            repository.assign(&team).await
        })
    }
}

/// What publishing a repository would do to the form applicants fill in, and what it takes.
#[derive(Clone, Debug)]
pub struct Publication {
    /// From the schema that is published, or from an empty one until there is one, to the draft.
    pub changes: SchemaDiff,
    /// What the draft lacks to be published.
    pub issues: Vec<SchemaIssue>,
    /// The rules that the draft doesn't fit, which send applications to its teams.
    pub routing_issues: Vec<RoutingIssue>,
    pub has_reviewers: bool,
    /// The teams that a rule sends applications to with nobody to review them.
    pub teams_without_members: Vec<NamedTeam>,
    /// Whether the repository was to close by now: once published, it would be closed at once.
    pub closing_time_has_passed: bool,
    /// Tells the publication from any other of the repository: one of a form that was changed or
    /// published since, or one that starts from another state. What confirms a publication sends
    /// back the version it was shown, so nothing else is published in its name.
    pub version: String,
    state: RepositoryState,
}

/// What is wrong with the rule that sends applications to a team.
#[derive(Clone, Debug, Serialize)]
pub struct RoutingIssue {
    pub team: NamedTeam,
    #[serde(flatten)]
    pub issue: RouteIssue,
}

#[derive(Clone, Debug, Serialize)]
pub struct NamedTeam {
    pub id: Uuid,
    pub name: String,
}

impl NamedTeam {
    fn of(team: &Team) -> Self {
        NamedTeam {
            id: team.id,
            name: team.name.clone(),
        }
    }
}

/// What a publication changed of the form applicants fill in.
#[derive(Clone, Debug, Serialize)]
pub struct PublishedChanges {
    /// Which of the repository's publications it was, from 1.
    pub number: usize,
    pub published_at: Timestamp,
    /// From the form published before it, or from no form for the first.
    pub changes: SchemaDiff,
    /// The closures and reopenings of the repository made with this revision published, in the
    /// order they were made. A reopening that published the revision comes first.
    pub state_changes: Vec<StateChange>,
}

/// A closure or a reopening of a repository, as the history of its form tells of it: without who
/// made it, which the reviewers who read the history have no use for.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct StateChange {
    /// The state the repository went to: closed, or published once it is reopened.
    pub state: RepositoryState,
    pub at: Timestamp,
}

/// The publication is no longer the one that was confirmed.
#[derive(Clone, Copy, Debug, thiserror::Error, Status)]
#[error("{}", lang::get!("The repository or its form has changed since this page was opened. Check it again before you confirm."))]
#[status(409)]
pub struct PublicationChanged;

impl Publication {
    fn version_of(state: RepositoryState, draft: &RepositoryRevision) -> laravel::Result<String> {
        let publication = serde_json::to_vec(&(state, draft.id, &draft.schema)).map_err(laravel::Error::from)?;

        Ok(Sha256::digest(publication)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect())
    }

    /// Why the repository can't be published as it is, unless it can.
    pub fn refusal(&self) -> Option<String> {
        if !self.has_reviewers {
            return Some(lang::get!(
                "A repository needs a default team with at least one member before it can be published."
            ));
        }

        if !self.issues.is_empty() {
            return Some(lang::get!(
                "The form of the repository has to be completed before it can be published."
            ));
        }

        if !self.teams_without_members.is_empty() {
            return Some(lang::get!(
                "The teams that a condition sends applications to need at least one member before the repository can be published."
            ));
        }

        if !self.routing_issues.is_empty() {
            return Some(lang::get!(
                "The conditions that send applications to the teams don't fit the form: correct them before it is published."
            ));
        }

        if self.closing_time_has_passed {
            return Some(lang::get!("The closing time of the repository has passed."));
        }

        // Only a published repository needs changes to publish: a closed one reopens as it was.
        if self.state == RepositoryState::Published && self.changes.is_empty() {
            return Some(lang::get!("The form of the repository has no changes to publish."));
        }

        None
    }
}

/// A revision is a draft until its repository is published, which dates it.
#[model]
pub struct RepositoryRevision {
    pub id: Uuid,
    pub repository_id: Uuid,
    /// The form the revision asks for. It holds nodes for the reviewers only, so it is left out
    /// of what a revision is written as: a page gets what its reader may see of it.
    #[default]
    #[serde(skip)]
    pub schema: Schema,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub repository: BelongsTo<Repository>,
}

impl RepositoryRevision {
    /// What keeps its schema from being published, as of `Schema::latest_now`: a condition is not
    /// told never to hold while an applicant somewhere can get it to. They are looked for away
    /// from the threads that answer requests: a form whose nodes all depend on each other may
    /// take a second.
    pub async fn issues(&self) -> laravel::Result<Vec<SchemaIssue>> {
        let now = Schema::latest_now();
        let schema = self.schema.clone();

        Ok(task::spawn_blocking(move || schema.issues(now)).await?)
    }
}

/// A change of state of a repository: from which state to which, when, by whom and from where.
/// The transitions of a repository are its log, which is only ever added to. Publishing the
/// changes to the form of a published repository is no transition: its revision tells of it.
#[model]
pub struct RepositoryTransition {
    pub id: Uuid,
    pub repository_id: Uuid,
    pub from_state: RepositoryState,
    pub to_state: RepositoryState,
    /// None when no user made the transition.
    pub user_id: Option<Uuid>,
    /// The revision that was published once the transition was made.
    pub repository_revision_id: Uuid,
    /// What the transition was made from: the browser of the user, or the name the application
    /// gives itself when it makes one on its own.
    pub user_agent: String,
    pub created_at: Timestamp,

    #[belongs_to]
    pub repository: BelongsTo<Repository>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub repository_revision: BelongsTo<RepositoryRevision>,
}
