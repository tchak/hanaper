use laravel::db;
use laravel::mail;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};

use crate::mail::AddedToOrganization;
use crate::models::{Repository, RepositoryPath, Team, User};

#[model]
pub struct Organization {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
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
    pub fn with_member(user: &User) -> db::Builder<Organization> {
        Organization::query().has_where(Organization::memberships, OrganizationMembership::user_id.eq(user.id))
    }

    pub async fn has_member(&self, user: &User) -> laravel::Result<bool> {
        self.memberships()
            .filter(OrganizationMembership::user_id.eq(user.id))
            .exists()
            .await
    }

    /// Makes the user a member, tells them by email, and drops the invitation that led here, if any.
    pub async fn add_member(&self, user: &User) -> laravel::Result<OrganizationMembership> {
        db::transaction(async |_| {
            let membership = create!(OrganizationMembership {
                organization: self,
                user,
            })
            .await?;

            self.invitations()
                .filter(OrganizationInvitation::email.is_in(user.addresses().await?))
                .delete()
                .await?;

            mail::to(user).queue(AddedToOrganization::new(self)?).await?;

            Ok(membership)
        })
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

impl OrganizationInvitation {
    pub const DAYS_VALID: i64 = 7;

    pub fn expiry() -> Timestamp {
        laravel::now().plus(Self::DAYS_VALID.days()).timestamp()
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at.is_past()
    }

    /// Turns every invitation that hasn't expired, and was sent to an address the user has confirmed,
    /// into a membership.
    pub async fn accept_all(user: &User) -> laravel::Result<()> {
        let invitations = OrganizationInvitation::query()
            .with(OrganizationInvitation::organization)
            .filter(OrganizationInvitation::email.is_in(user.confirmed_addresses().await?))
            .filter(OrganizationInvitation::expires_at.is_future())
            .get()
            .await?;

        for invitation in invitations {
            if invitation.organization.has_member(user).await? {
                invitation.delete().await?;
            } else {
                invitation.organization.add_member(user).await?;
            }
        }

        Ok(())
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
            expires_at: OrganizationInvitation::expiry(),
        })
    }

    pub fn expired(self) -> Self {
        self.state(|invitation, _| invitation.expires_at(laravel::now().minus(1.day()).timestamp()))
    }
}
