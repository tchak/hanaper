use laravel::db::{self, Condition};
use laravel::lang;
use laravel::mail;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};

use crate::mail::InvitedToTeam;
use crate::models::{
    Application, ApplicationChangeset, ChangesetKind, Invitation, Invites, Organization, Repository, TeamAssignment,
    User, UserEmail, invitation,
};

#[model]
pub struct Team {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[has_many]
    pub memberships: HasMany<TeamMembership>,
    #[has_many]
    pub invitations: HasMany<TeamInvitation>,
    #[belongs_to_many]
    pub repositories: BelongsToMany<Repository, TeamAssignment>,
    /// The applications submitted to the team, to any of its repositories.
    #[has_many]
    pub applications: HasMany<Application>,
}

impl Team {
    pub const MAX_PER_ORGANIZATION: u64 = 200;

    pub fn with_member(user: &User) -> db::Builder<Team> {
        Team::query().has_where(Team::memberships, TeamMembership::user_id.eq(user.id))
    }

    /// The team as it is now, locked until the transaction ends. What adds to its members or takes
    /// them away waits here for whatever else does.
    pub async fn locked(&self) -> laravel::Result<Team> {
        Team::query()
            .filter(Team::id.eq(self.id))
            .lock_for_update()
            .first_or_fail()
            .await
    }

    /// Removes the member, unless they are the last one of a team that a repository relies on. What
    /// they have open as a reviewer goes with what let them open it.
    pub async fn remove_member(&self, membership: TeamMembership) -> laravel::Result<()> {
        db::transaction(async |_| {
            // Whatever decides if these repositories keep their reviewers waits here: publishing
            // them, changing their default team, or removing the members of their teams.
            Repository::query()
                .has_where(Repository::teams, Team::id.eq(self.id))
                .order_by(Repository::id)
                .lock_for_update()
                .get()
                .await?;

            // So does making it the default team of a repository it was assigned to since, and
            // opening a changeset as one of its members.
            self.locked().await?;

            let last = !self
                .memberships()
                .filter(TeamMembership::id.ne(membership.id))
                .exists()
                .await?;

            if last && self.is_relied_on().await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A repository that is no longer a draft relies on this team to review its applications, so it must keep at least one member."),
                ));
            }

            self.discard_open_of(membership.user_id).await?;

            membership.delete().await
        })
        .await
    }

    /// Discards what the member has open as a reviewer of the applications submitted to the team,
    /// with the team locked, which keeps them from opening another. The applications are locked in
    /// the order of their ids, for the writes under way to be done.
    async fn discard_open_of(&self, member: Uuid) -> laravel::Result<()> {
        let theirs = || {
            ApplicationChangeset::all_open(&ChangesetKind::OF_REVIEWERS)
                .filter(ApplicationChangeset::author_id.eq(member))
                .has_where(ApplicationChangeset::application, Application::team_id.eq(self.id))
        };
        let written_to: Vec<Uuid> = theirs().pluck(ApplicationChangeset::application_id).await?;

        Application::query()
            .filter(Application::id.is_in(written_to))
            .order_by(Application::id)
            .lock_for_update()
            .get()
            .await?;

        theirs().delete().await?;

        Ok(())
    }

    /// Whether the team has to keep a member, because a repository that is no longer a draft relies
    /// on it for its applications: see `Repository::relying_on`.
    pub async fn is_relied_on(&self) -> laravel::Result<bool> {
        Repository::relying_on(self).exists().await
    }

    /// A team can be deleted while nobody belongs to it and no repository is assigned to it.
    pub async fn can_be_deleted(&self) -> laravel::Result<bool> {
        Ok(!self.memberships().exists().await? && !self.repositories().query().exists().await?)
    }

    /// Deletes the team, as long as it can still be.
    pub async fn delete_unused(self) -> laravel::Result<()> {
        db::transaction(async |_| {
            // A member being added, or the team being assigned to a repository, goes first.
            self.locked().await?;

            if !self.can_be_deleted().await? {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("A team that has members or repositories can't be deleted."),
                ));
            }

            self.delete().await
        })
        .await
    }
}

impl Invites for Team {
    type Invitation = TeamInvitation;

    fn already_member() -> String {
        lang::get!("This person is already a member of the team.")
    }

    fn too_many_invited() -> String {
        lang::get!(
            "Too many invitations to the team are waiting for an answer. Cancel some, or wait for them to expire."
        )
    }

    async fn lock(&self) -> laravel::Result<()> {
        self.locked().await?;

        Ok(())
    }

    async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        self.memberships()
            .filter(TeamMembership::user_id.eq(user.id))
            .exists()
            .await
    }

    async fn enrol(&self, user: &User) -> laravel::Result<()> {
        create!(TeamMembership { team: self, user }).await?;

        Ok(())
    }

    async fn record_invitation(&self, email: &str, inviter: &User) -> laravel::Result<()> {
        create!(TeamInvitation {
            team: self,
            email,
            expires_at: invitation::expiry(),
            invited_by: inviter,
        })
        .await?;

        Ok(())
    }

    async fn send_invitation(&self, email: &str, inviter: &User, invitee: Option<&User>) -> laravel::Result<()> {
        let organization = Organization::find_or_fail(self.organization_id).await?;

        mail::to(invitation::recipient(email, invitee))
            .queue(InvitedToTeam::new(self, &organization, inviter, invitee.is_some())?)
            .await?;

        Ok(())
    }

    async fn invitations_to(&self, addresses: &[String]) -> laravel::Result<Vec<TeamInvitation>> {
        self.invitations()
            .filter(TeamInvitation::email.is_in(addresses.iter().cloned()))
            .get()
            .await
    }

    async fn count_waiting(&self) -> laravel::Result<u64> {
        self.invitations()
            .filter(TeamInvitation::expires_at.is_future())
            .filter(TeamInvitation::declined_at.is_null())
            .count()
            .await
    }
}

/// What makes a user a reviewer of the applications the team is given. It is independent of being a
/// member of the organization, which is to manage it: a team has members who never were one, and
/// whoever leaves the organization, or is removed from it, stays in its teams until they leave
/// those or are removed from them. This is a product decision, not an oversight.
#[model]
pub struct TeamMembership {
    pub id: Uuid,
    pub team_id: Uuid,
    pub user_id: Uuid,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub team: BelongsTo<Team>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct TeamInvitation {
    pub id: Uuid,
    pub team_id: Uuid,
    pub email: String,
    pub expires_at: Timestamp,
    pub declined_at: Option<Timestamp>,
    #[serde(skip)]
    pub invited_by_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub team: BelongsTo<Team>,
    #[belongs_to]
    pub invited_by: BelongsTo<Option<User>>,
}

impl TeamInvitation {
    /// The invitations that expired long enough ago to be forgotten.
    pub fn is_stale() -> Condition {
        TeamInvitation::expires_at.lt(invitation::forgotten_before())
    }

    /// The invitations waiting for the user to answer them, sent to any of the addresses they
    /// confirmed. Anybody can add an address to their account: until they confirm it, what was
    /// sent to it isn't theirs to know of.
    pub fn waiting_for(user: &User) -> db::Builder<TeamInvitation> {
        TeamInvitation::query()
            .filter(TeamInvitation::email.is_in(UserEmail::confirmed_addresses_of(user)))
            .filter(TeamInvitation::expires_at.is_future())
            .filter(TeamInvitation::declined_at.is_null())
    }
}

impl Invitation for TeamInvitation {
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

#[factory(Team)]
pub struct TeamFactory;

impl TeamFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Team> {
        create!(Team {
            organization: Organization::factory(),
            name: fake.company(),
            description: fake.sentence(),
        })
    }

    pub fn with_member(self, user: &User) -> Self {
        self.has(
            Team::memberships,
            TeamMembership::factory().for_(TeamMembership::user, user),
        )
    }
}

#[factory(TeamMembership)]
pub struct TeamMembershipFactory;

impl TeamMembershipFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<TeamMembership> {
        create!(TeamMembership {
            team: Team::factory(),
            user: User::factory(),
        })
    }
}

#[factory(TeamInvitation)]
pub struct TeamInvitationFactory;

impl TeamInvitationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TeamInvitation> {
        create!(TeamInvitation {
            team: Team::factory(),
            email: fake.unique().email(),
            expires_at: invitation::expiry(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|invitation, _| invitation.expires_at(laravel::now().minus(1.day()).timestamp()))
    }

    pub fn declined(self) -> Self {
        self.state(|invitation, _| invitation.declined_at(laravel::now().timestamp()))
    }
}
