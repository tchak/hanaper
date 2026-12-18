use laravel::db;
use laravel::mail;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};

use crate::mail::{AddedToTeam, InvitedToTeam};
use crate::models::{Application, Invitation, Invites, Organization, Repository, User, invitation};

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
    pub repositories: BelongsToMany<Repository>,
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

    /// Removes the member, unless they are the last one of a team that a repository relies on.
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

            // So does making it the default team of a repository it was assigned to since.
            self.locked().await?;

            let last = !self
                .memberships()
                .filter(TeamMembership::id.ne(membership.id))
                .exists()
                .await?;

            if last && self.is_relied_on().await? {
                return Err(laravel::abort_with(
                    409,
                    "This team is the default team of a repository that is no longer a draft, so it must keep at least one member.",
                ));
            }

            membership.delete().await
        })
        .await
    }

    /// Whether the team has to keep a member, because it is the default team of a repository
    /// that is no longer a draft.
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
                    "A team that has members or repositories can't be deleted.",
                ));
            }

            self.delete().await
        })
        .await
    }
}

impl Invites for Team {
    type Invitation = TeamInvitation;

    const NOUN: &str = "team";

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

        let organization = Organization::find_or_fail(self.organization_id).await?;

        mail::to(user).queue(AddedToTeam::new(self, &organization)?).await?;

        Ok(())
    }

    async fn invite(&self, email: &str) -> laravel::Result<()> {
        create!(TeamInvitation {
            team: self,
            email,
            expires_at: invitation::expiry(),
        })
        .await?;

        Ok(())
    }

    async fn send_invitation(&self, email: &str, registered: bool) -> laravel::Result<()> {
        let organization = Organization::find_or_fail(self.organization_id).await?;

        mail::to(email)
            .queue(InvitedToTeam::new(self, &organization, registered)?)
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
            .count()
            .await
    }
}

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
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub team: BelongsTo<Team>,
}

impl Invitation for TeamInvitation {
    type To = Team;

    fn to(&self) -> &Team {
        &self.team
    }

    fn expires_at(&self) -> Timestamp {
        self.expires_at
    }

    async fn renew(mut self) -> laravel::Result<()> {
        update!(self {
            expires_at: invitation::expiry()
        })
        .await
    }

    async fn withdraw(self) -> laravel::Result<()> {
        self.delete().await
    }

    async fn pending_for(addresses: Vec<String>) -> laravel::Result<Vec<Self>> {
        TeamInvitation::query()
            .with(TeamInvitation::team)
            .filter(TeamInvitation::email.is_in(addresses))
            .filter(TeamInvitation::expires_at.is_future())
            .order_by(TeamInvitation::team_id)
            .get()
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
}
