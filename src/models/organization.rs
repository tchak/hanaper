use laravel::db;
use laravel::mail;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};

use crate::mail::{AddedToOrganization, InvitedToOrganization};
use crate::models::{Invitation, Invites, Repository, RepositoryPath, Team, User, invitation};

#[model]
pub struct Organization {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    /// The user who created it, if it is known. They may have left it since.
    #[serde(skip)]
    pub created_by_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub memberships: HasMany<OrganizationMembership>,
    #[has_many]
    pub invitations: HasMany<OrganizationInvitation>,
    #[has_many]
    pub teams: HasMany<Team>,
    #[has_many]
    pub repositories: HasMany<Repository>,
    /// Every path the organization's repositories have taken, including those they released.
    #[has_many]
    pub paths: HasMany<RepositoryPath>,
}

impl Organization {
    /// How many organizations a user can create. They can't be deleted.
    pub const MAX_PER_CREATOR: u64 = 20;

    pub fn with_member(user: &User) -> db::Builder<Organization> {
        Organization::query().has_where(Organization::memberships, OrganizationMembership::user_id.eq(user.id))
    }

    /// The organization as it is now, locked until the transaction ends. What adds to its members,
    /// teams or repositories, and has to count them first, waits here for whatever else does.
    pub async fn locked(&self) -> laravel::Result<Organization> {
        Organization::query()
            .filter(Organization::id.eq(self.id))
            .lock_for_update()
            .first_or_fail()
            .await
    }
}

impl Invites for Organization {
    type Invitation = OrganizationInvitation;

    const NOUN: &str = "organisation";

    async fn lock(&self) -> laravel::Result<()> {
        self.locked().await?;

        Ok(())
    }

    async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        self.memberships()
            .filter(OrganizationMembership::user_id.eq(user.id))
            .exists()
            .await
    }

    async fn enrol(&self, user: &User) -> laravel::Result<()> {
        create!(OrganizationMembership {
            organization: self,
            user,
        })
        .await?;

        mail::to(user).queue(AddedToOrganization::new(self)?).await?;

        Ok(())
    }

    async fn invite(&self, email: &str) -> laravel::Result<()> {
        create!(OrganizationInvitation {
            organization: self,
            email,
            expires_at: invitation::expiry(),
        })
        .await?;

        Ok(())
    }

    async fn send_invitation(&self, email: &str, registered: bool) -> laravel::Result<()> {
        mail::to(email)
            .queue(InvitedToOrganization::new(self, registered)?)
            .await?;

        Ok(())
    }

    async fn invitations_to(&self, addresses: &[String]) -> laravel::Result<Vec<OrganizationInvitation>> {
        self.invitations()
            .filter(OrganizationInvitation::email.is_in(addresses.iter().cloned()))
            .get()
            .await
    }

    async fn count_waiting(&self) -> laravel::Result<u64> {
        self.invitations()
            .filter(OrganizationInvitation::expires_at.is_future())
            .count()
            .await
    }
}

#[model]
pub struct OrganizationMembership {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub user_id: Uuid,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct OrganizationInvitation {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub email: String,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
}

impl Invitation for OrganizationInvitation {
    type To = Organization;

    fn to(&self) -> &Organization {
        &self.organization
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
        OrganizationInvitation::query()
            .with(OrganizationInvitation::organization)
            .filter(OrganizationInvitation::email.is_in(addresses))
            .filter(OrganizationInvitation::expires_at.is_future())
            .order_by(OrganizationInvitation::organization_id)
            .get()
            .await
    }
}

#[factory(Organization)]
pub struct OrganizationFactory;

impl OrganizationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Organization> {
        create!(Organization {
            name: fake.company(),
            description: fake.sentence(),
        })
    }

    pub fn with_member(self, user: &User) -> Self {
        self.has(
            Organization::memberships,
            OrganizationMembership::factory().for_(OrganizationMembership::user, user),
        )
    }
}

#[factory(OrganizationMembership)]
pub struct OrganizationMembershipFactory;

impl OrganizationMembershipFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<OrganizationMembership> {
        create!(OrganizationMembership {
            organization: Organization::factory(),
            user: User::factory(),
        })
    }
}

#[factory(OrganizationInvitation)]
pub struct OrganizationInvitationFactory;

impl OrganizationInvitationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<OrganizationInvitation> {
        create!(OrganizationInvitation {
            organization: Organization::factory(),
            email: fake.unique().email(),
            expires_at: invitation::expiry(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|invitation, _| invitation.expires_at(laravel::now().minus(1.day()).timestamp()))
    }
}
