use laravel::db;
use laravel::mail;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};

use crate::mail::AddedToTeam;
use crate::models::{Organization, OrganizationInvitation, Repository, User};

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
}

impl Team {
    pub fn with_member(user: &User) -> db::Builder<Team> {
        Team::query().has_where(Team::memberships, TeamMembership::user_id.eq(user.id))
    }

    pub async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        self.memberships()
            .filter(TeamMembership::user_id.eq(user.id))
            .exists()
            .await
    }

    /// Removes the member, unless they are the last one of a team that a repository relies on.
    pub async fn remove_member(&self, membership: TeamMembership) -> laravel::Result<()> {
        db::transaction(async |_| {
            // Whatever decides if these repositories keep their reviewers waits here: publishing
            // them, unassigning their teams, or removing the members of those teams.
            Repository::query()
                .has_where(Repository::teams, Team::id.eq(self.id))
                .order_by(Repository::id)
                .lock_for_update()
                .get()
                .await?;

            let last = !self
                .memberships()
                .filter(TeamMembership::id.ne(membership.id))
                .exists()
                .await?;

            if last && self.is_relied_on().await? {
                return Err(laravel::abort_with(
                    409,
                    "A repository that is no longer a draft relies on this team, which must keep at least one member.",
                ));
            }

            membership.delete().await
        })
        .await
    }

    /// Whether the team has to keep a member, because one of its repositories is no longer a
    /// draft and has no other team with members to review its applications.
    pub async fn is_relied_on(&self) -> laravel::Result<bool> {
        for repository in self.repositories().query().get().await? {
            if !repository.can_do_without(self).await? {
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// A team can be deleted while nobody belongs to it and no repository is assigned to it.
    pub async fn can_be_deleted(&self) -> laravel::Result<bool> {
        Ok(!self.memberships().exists().await? && !self.repositories().query().exists().await?)
    }

    /// Whether the user belongs to the organization the team is part of, which is what lets them manage it.
    pub async fn is_managed_by(&self, user: &User) -> laravel::Result<bool> {
        Organization::with_member(user)
            .filter(Organization::id.eq(self.organization_id))
            .exists()
            .await
    }

    /// Makes the user a member, tells them by email, and drops the invitation that led here, if any.
    pub async fn add_member(&self, user: &User) -> laravel::Result<TeamMembership> {
        db::transaction(async |_| {
            let membership = create!(TeamMembership { team: self, user }).await?;

            self.invitations()
                .filter(TeamInvitation::email.is_in(user.addresses().await?))
                .delete()
                .await?;

            let organization = Organization::find_or_fail(self.organization_id).await?;

            mail::to(user).queue(AddedToTeam::new(self, &organization)?).await?;

            Ok(membership)
        })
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

impl TeamInvitation {
    pub const DAYS_VALID: i64 = OrganizationInvitation::DAYS_VALID;

    pub fn expiry() -> Timestamp {
        laravel::now().plus(Self::DAYS_VALID.days()).timestamp()
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at.is_past()
    }

    /// Turns every invitation that hasn't expired, and was sent to an address the user has confirmed,
    /// into a membership.
    pub async fn accept_all(user: &User) -> laravel::Result<()> {
        let invitations = TeamInvitation::query()
            .with(TeamInvitation::team)
            .filter(TeamInvitation::email.is_in(user.confirmed_addresses().await?))
            .filter(TeamInvitation::expires_at.is_future())
            .get()
            .await?;

        for invitation in invitations {
            if invitation.team.has_member(user).await? {
                invitation.delete().await?;
            } else {
                invitation.team.add_member(user).await?;
            }
        }

        Ok(())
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
            expires_at: TeamInvitation::expiry(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|invitation, _| invitation.expires_at(laravel::now().minus(1.day()).timestamp()))
    }
}
