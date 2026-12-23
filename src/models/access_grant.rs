use laravel::db::{self, Condition, col};
use laravel::lang;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, join_row, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{Application, Organization, Repository, Team, TeamMembership, User};

/// What a grant lets its tokens do with a kind of resource. Writing includes reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Read,
    Write,
}

/// Which of the user's resources of a kind a grant reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// Every one of the user's, those that come later included.
    All,
    /// Those the grant selects.
    Picked,
    /// Only what is on the repositories the grant selects for the kind: managing them, reviewing
    /// them, or applying to them, with applications started later included.
    Repositories,
}

/// The kinds of resource a grant gives access to, which its repositories are selected for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum GrantKind {
    Organizations,
    Teams,
    Applications,
}

/// A resource a token may be refused, by the kind of access it stands for: managing an
/// organization, reviewing for a team, or applying with an application. Each says the repository
/// it is about, when it is about one, for the grants that only reach some repositories.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Granted {
    /// Managing the organization: one of its repositories, or, with none, the organization itself.
    Organization {
        organization: Uuid,
        repository: Option<Uuid>,
    },
    /// Reviewing for the team: the applications of one of its repositories, or, with none, the
    /// team itself.
    Team { team: Uuid, repository: Option<Uuid> },
    /// Applying to the repository: with an application, or, with none, by starting one.
    Application {
        application: Option<Uuid>,
        repository: Uuid,
    },
}

impl Granted {
    fn repository(self) -> Option<Uuid> {
        match self {
            Granted::Organization { repository, .. } | Granted::Team { repository, .. } => repository,
            Granted::Application { repository, .. } => Some(repository),
        }
    }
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
    #[default]
    pub organization_reach: Reach,
    pub team_permission: Option<Permission>,
    #[default]
    pub team_reach: Reach,
    pub application_permission: Option<Permission>,
    #[default]
    pub application_reach: Reach,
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
    /// The repositories the tokens manage, when they reach no more of the organizations.
    #[belongs_to_many(filter = AccessGrantRepository::kind.eq(GrantKind::Organizations))]
    pub managed_repositories: BelongsToMany<Repository, AccessGrantRepository>,
    /// The repositories the tokens review, when they reach no more of the teams.
    #[belongs_to_many(filter = AccessGrantRepository::kind.eq(GrantKind::Teams))]
    pub reviewed_repositories: BelongsToMany<Repository, AccessGrantRepository>,
    /// The repositories the tokens apply to, when they reach no more of the applications.
    #[belongs_to_many(filter = AccessGrantRepository::kind.eq(GrantKind::Applications))]
    pub applied_repositories: BelongsToMany<Repository, AccessGrantRepository>,
}

/// A repository a grant selects, and for which kind of resource.
#[join_row(table = "access_grant_repository")]
pub struct AccessGrantRepository {
    pub kind: GrantKind,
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
                lang::get!("This account has as many access tokens as it can hold. Revoke one first."),
            ));
        }

        Ok(())
    }

    /// The id of the grant the current request was authenticated with, if a token authenticated
    /// it. A job queued by such a request has it too.
    pub fn current_id() -> Option<Uuid> {
        laravel::context::get_hidden(Self::CONTEXT_KEY)
    }

    /// The grant as the request first read it, or none once it is revoked. The guard that
    /// authenticates with it and the policies that ask what it permits go by the same one.
    pub async fn remembered(id: Uuid) -> laravel::Result<Option<AccessGrant>> {
        remembered_grant(id).await
    }

    /// Whether the grant lets its tokens do what is `needed` with the resource.
    pub async fn permits(&self, resource: Granted, needed: Permission) -> laravel::Result<bool> {
        let (given, reach) = match resource {
            Granted::Organization { .. } => (self.organization_permission, self.organization_reach),
            Granted::Team { .. } => (self.team_permission, self.team_reach),
            Granted::Application { .. } => (self.application_permission, self.application_reach),
        };

        if !given.is_some_and(|given| given >= needed) {
            return Ok(false);
        }

        match reach {
            Reach::All => Ok(true),
            Reach::Picked => self.picks(resource).await,
            Reach::Repositories => match resource.repository() {
                Some(repository) => self.picks_repository(resource, repository).await,
                None => Ok(false),
            },
        }
    }

    /// Drops what the user's grants picked of a kind that the user no longer reaches. A pick lasts
    /// as long as the user reaches what it picked, and doesn't come back when they do again: that
    /// takes picking it for a new token.
    pub async fn forget_unreached(user: &User, kind: GrantKind) -> laravel::Result<()> {
        let (table, column, theirs, their_repositories) = match kind {
            GrantKind::Organizations => (
                "access_grant_organization",
                "organization_id",
                Organization::with_member(user).select_column(Organization::id),
                Repository::managed_by(user),
            ),
            GrantKind::Teams => (
                "access_grant_team",
                "team_id",
                Team::with_member(user).select_column(Team::id),
                Repository::with_member(user),
            ),
            GrantKind::Applications => (
                "access_grant_application",
                "application_id",
                Application::with_owner(user).select_column(Application::id),
                Repository::applied_to_by(user),
            ),
        };
        let grants = || {
            AccessGrant::query()
                .filter(Self::of(user))
                .select_column(AccessGrant::id)
        };

        db::table(table)
            .filter(col("access_grant_id").is_in(grants()))
            .filter(col(column).is_not_in(theirs))
            .delete()
            .await?;
        db::table("access_grant_repository")
            .filter(col("access_grant_id").is_in(grants()))
            .filter(AccessGrantRepository::kind.eq(kind))
            .filter(col("repository_id").is_not_in(their_repositories.select_column(Repository::id)))
            .delete()
            .await?;

        Ok(())
    }

    /// Drops the repository from what was picked to review by those who no longer review it, once
    /// a team stops being assigned to it: nobody left a team, so nothing else says they lost it.
    pub async fn forget_unreviewed(repository: &Repository) -> laravel::Result<()> {
        let teams = Team::query()
            .has_where(Team::repositories, Repository::id.eq(repository.id))
            .select_column(Team::id);
        let reviewers = TeamMembership::query()
            .filter(TeamMembership::team_id.is_in(teams))
            .select_column(TeamMembership::user_id);
        let theirs = AccessGrant::query()
            .filter(AccessGrant::user_id.is_in(reviewers))
            .select_column(AccessGrant::id);

        db::table("access_grant_repository")
            .filter(col("repository_id").eq(repository.id))
            .filter(AccessGrantRepository::kind.eq(GrantKind::Teams))
            .filter(col("access_grant_id").is_not_in(theirs))
            .delete()
            .await?;

        Ok(())
    }

    async fn picks(&self, resource: Granted) -> laravel::Result<bool> {
        match resource {
            Granted::Organization { organization, .. } => {
                self.organizations()
                    .query()
                    .filter(Organization::id.eq(organization))
                    .exists()
                    .await
            }
            Granted::Team { team, .. } => self.teams().query().filter(Team::id.eq(team)).exists().await,
            Granted::Application {
                application: Some(application),
                ..
            } => {
                self.applications()
                    .query()
                    .filter(Application::id.eq(application))
                    .exists()
                    .await
            }
            // The applications picked are the ones there were: a new one isn't among them.
            Granted::Application { application: None, .. } => Ok(false),
        }
    }

    async fn picks_repository(&self, resource: Granted, repository: Uuid) -> laravel::Result<bool> {
        let repositories = match resource {
            Granted::Organization { .. } => self.managed_repositories(),
            Granted::Team { .. } => self.reviewed_repositories(),
            Granted::Application { .. } => self.applied_repositories(),
        };

        repositories
            .query()
            .filter(Repository::id.eq(repository))
            .exists()
            .await
    }
}

#[laravel::once]
async fn remembered_grant(id: Uuid) -> laravel::Result<Option<AccessGrant>> {
    AccessGrant::find(id).await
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
        self.state(move |grant, _| grant.organization_permission(permission).organization_reach(Reach::All))
    }

    /// Lets the tokens manage, this much, the repositories the grant selects for organizations.
    pub fn managed_repositories(self, permission: Permission) -> Self {
        self.state(move |grant, _| {
            grant
                .organization_permission(permission)
                .organization_reach(Reach::Repositories)
        })
    }

    /// Lets the tokens review, this much, the repositories the grant selects for teams.
    pub fn reviewed_repositories(self, permission: Permission) -> Self {
        self.state(move |grant, _| grant.team_permission(permission).team_reach(Reach::Repositories))
    }

    /// Lets the tokens do this much with the applications the grant selects.
    pub fn applications(self, permission: Permission) -> Self {
        self.state(move |grant, _| grant.application_permission(permission))
    }

    /// Lets the tokens apply, this much, to the repositories the grant selects for applications.
    pub fn applied_repositories(self, permission: Permission) -> Self {
        self.state(move |grant, _| {
            grant
                .application_permission(permission)
                .application_reach(Reach::Repositories)
        })
    }
}
