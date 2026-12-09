use laravel::auth::{Access, policy};
use laravel::db;
use laravel::mail;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};

use crate::mail::AddedToTeam;
use crate::models::{Organization, OrganizationInvitation, User};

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
                .filter(TeamInvitation::email.eq(&user.email))
                .delete()
                .await?;

            let organization = Organization::find_or_fail(self.organization_id).await?;

            mail::to(user).queue(AddedToTeam::new(self, &organization)?).await?;

            Ok(membership)
        })
        .await
    }
}

pub struct TeamPolicy;

#[policy]
impl TeamPolicy {
    /// A team is visible to its own members and to the members of its organization.
    pub async fn view(user: &User, team: &Team) -> laravel::Result<Access> {
        Ok(if team.has_member(user).await? || team.is_managed_by(user).await? {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        })
    }

    /// Only the organization's members change a team's details and members.
    pub async fn update(user: &User, team: &Team) -> laravel::Result<Access> {
        if team.is_managed_by(user).await? {
            return Ok(Access::allow());
        }

        Ok(if team.has_member(user).await? {
            Access::deny("Only members of the organisation can manage its teams.")
        } else {
            Access::deny_as_not_found()
        })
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

    /// Turns every invitation sent to the user's address that hasn't expired into a membership.
    pub async fn accept_all(user: &User) -> laravel::Result<()> {
        let invitations = TeamInvitation::query()
            .with(TeamInvitation::team)
            .filter(TeamInvitation::email.eq(&user.email))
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
