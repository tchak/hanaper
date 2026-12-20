use laravel::db::Condition;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{Application, Organization, Team, User};

/// What a grant lets its tokens do with a kind of resource. Writing includes reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Read,
    Write,
}

/// A resource a token may be refused, by the kind of access it stands for: managing an
/// organization, reviewing for a team, or applying with an application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Granted {
    Organization(Uuid),
    Team(Uuid),
    Application(Uuid),
}

/// What a user let the tokens of a grant do on their behalf. It only narrows what the user can
/// do themselves: their memberships still decide, and a token is refused whatever the grant
/// doesn't permit as well.
#[model]
pub struct AccessGrant {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub organization_permission: Option<Permission>,
    /// Every organization of the user, those they join later included, rather than those selected.
    #[default]
    pub all_organizations: bool,
    pub team_permission: Option<Permission>,
    #[default]
    pub all_teams: bool,
    pub application_permission: Option<Permission>,
    #[default]
    pub all_applications: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub tokens: HasMany<AccessToken>,
    #[belongs_to_many]
    pub organizations: BelongsToMany<Organization>,
    #[belongs_to_many]
    pub teams: BelongsToMany<Team>,
    #[belongs_to_many]
    pub applications: BelongsToMany<Application>,
}

impl AccessGrant {
    /// Where the guard leaves the id of the grant a request was authenticated with.
    pub const CONTEXT_KEY: &str = "access_grant";

    pub const MAX_PER_USER: u64 = 50;

    pub fn of(user: &User) -> Condition {
        AccessGrant::user_id.eq(user.id)
    }

    /// Refuses a user who has as many grants as an account can hold.
    pub async fn check_room_for_one_more(user: &User) -> laravel::Result<()> {
        if AccessGrant::query().filter(Self::of(user)).count().await? >= Self::MAX_PER_USER {
            return Err(laravel::abort_with(
                409,
                "This account has as many access tokens as it can hold. Revoke one first.",
            ));
        }

        Ok(())
    }

    /// The grant the current request was authenticated with, if a token authenticated it.
    pub async fn current() -> laravel::Result<Option<AccessGrant>> {
        current_grant().await
    }

    /// Whether the grant lets its tokens do what is `needed` with the resource.
    pub async fn permits(&self, resource: Granted, needed: Permission) -> laravel::Result<bool> {
        let (given, all) = match resource {
            Granted::Organization(_) => (self.organization_permission, self.all_organizations),
            Granted::Team(_) => (self.team_permission, self.all_teams),
            Granted::Application(_) => (self.application_permission, self.all_applications),
        };

        if !given.is_some_and(|given| given >= needed) {
            return Ok(false);
        }

        if all {
            return Ok(true);
        }

        match resource {
            Granted::Organization(id) => {
                self.organizations()
                    .query()
                    .filter(Organization::id.eq(id))
                    .exists()
                    .await
            }
            Granted::Team(id) => self.teams().query().filter(Team::id.eq(id)).exists().await,
            Granted::Application(id) => {
                self.applications()
                    .query()
                    .filter(Application::id.eq(id))
                    .exists()
                    .await
            }
        }
    }
}

#[laravel::once]
async fn current_grant() -> laravel::Result<Option<AccessGrant>> {
    match laravel::context::get_hidden::<Uuid>(AccessGrant::CONTEXT_KEY) {
        Some(id) => AccessGrant::find(id).await,
        None => Ok(None),
    }
}

/// A bearer token that carries a grant until it expires.
#[model]
pub struct AccessToken {
    pub id: Uuid,
    pub access_grant_id: Uuid,
    /// See `hash_of`: the token itself is never stored.
    #[serde(skip)]
    pub token_hash: String,
    pub expires_at: Timestamp,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub access_grant: BelongsTo<AccessGrant>,
}

impl AccessToken {
    /// What every token starts with, which tells it apart from any other secret it is found with.
    pub const PREFIX: &str = "dn_";

    /// Creates a token for the grant, and returns it: this is the only time it can be read.
    pub async fn issue(grant: &AccessGrant, expires_at: Timestamp) -> laravel::Result<String> {
        let token = format!("{}{}", Self::PREFIX, laravel::str::random(40));

        create!(AccessToken {
            access_grant: grant,
            token_hash: Self::hash_of(&token),
            expires_at,
        })
        .await?;

        Ok(token)
    }

    /// What is stored of a token. A token is random enough that a plain digest can't be reversed.
    pub fn hash_of(token: &str) -> String {
        Sha256::digest(token).iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn is_live() -> Condition {
        AccessToken::expires_at.gt(laravel::now().timestamp())
    }

    pub fn is_expired() -> Condition {
        AccessToken::expires_at.le(laravel::now().timestamp())
    }
}

#[factory(AccessGrant)]
pub struct AccessGrantFactory;

impl AccessGrantFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AccessGrant> {
        create!(AccessGrant {
            user: User::factory(),
            name: fake.sentence(),
        })
    }

    /// Lets the tokens do this much with the organizations the grant selects.
    pub fn organizations(self, permission: Permission) -> Self {
        self.state(move |grant, _| grant.organization_permission(permission))
    }

    /// Lets the tokens do this much with every organization of the user.
    pub fn all_organizations(self, permission: Permission) -> Self {
        self.state(move |grant, _| grant.organization_permission(permission).all_organizations(true))
    }
}
