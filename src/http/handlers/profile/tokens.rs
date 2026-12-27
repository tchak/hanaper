use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::mail;
use laravel::model::{Model, create};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::profile::confirmation;
use crate::http::{Notice, SingleLine, render_page};
use crate::mail::AccessTokenCreated;
use crate::models::{
    AccessGrant, AccessToken, Application, Organization, Permission, Reach, Repository, RepositoryRevision, Team, User,
};
use crate::policies::AccessGrantPolicy;

/// How long a token lasts. None lasts for good: a token that leaks keeps working until it expires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Lifetime {
    Week,
    Month,
    Quarter,
    Year,
}

impl Lifetime {
    /// The longest a token that reaches all of a kind lasts: it reaches what the user gets later
    /// too, so it shouldn't outlive their memory of making it.
    const MAX_DAYS_REACHING_ALL: i64 = 30;

    fn days(self) -> i64 {
        match self {
            Lifetime::Week => 7,
            Lifetime::Month => 30,
            Lifetime::Quarter => 90,
            Lifetime::Year => 365,
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewAccessToken {
    #[validate(required, max_length(100), SingleLine)]
    name: String,
    #[validate(required)]
    lifetime: Lifetime,
    organizations: Scope,
    teams: Scope,
    applications: Scope,
}

/// What a token may do with one kind of resource, and to which of the user's.
#[laravel::input]
pub struct Scope {
    permission: Option<Permission>,
    #[validate(required)]
    reach: Reach,
    /// The resources picked, when it reaches those picked.
    #[validate(distinct, max_items(200))]
    ids: Vec<Uuid>,
    /// The repositories picked, when it reaches what is on them only.
    #[validate(distinct, max_items(200))]
    repository_ids: Vec<Uuid>,
}

impl Scope {
    /// The resources picked, when the token is given those it picks.
    fn picked(&self) -> &[Uuid] {
        if self.permission.is_some() && self.reach == Reach::Picked {
            &self.ids
        } else {
            &[]
        }
    }

    /// The repositories picked, when the token is given only what is on them.
    fn repositories(&self) -> &[Uuid] {
        if self.permission.is_some() && self.reach == Reach::Repositories {
            &self.repository_ids
        } else {
            &[]
        }
    }
}

/// The user's tokens, the latest first.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let grants = AccessGrant::query()
        .filter(AccessGrant::of(&user))
        .with((
            AccessGrant::tokens,
            AccessGrant::organizations,
            AccessGrant::teams,
            AccessGrant::applications,
            AccessGrant::managed_repositories,
            AccessGrant::reviewed_repositories,
            AccessGrant::applied_repositories,
        ))
        .order_by(AccessGrant::created_at.desc())
        .order_by(AccessGrant::id.desc())
        .get()
        .await?;

    let applications: Vec<Application> = grants
        .iter()
        .flat_map(|grant| grant.applications.iter().cloned())
        .collect();
    let repositories = Application::repositories_of(&applications).await?;

    let tokens: Vec<_> = grants
        .iter()
        .map(|grant| {
            // A personal grant has a single token, which says when it expires and when it was used.
            let token = grant.tokens.iter().max_by_key(|token| token.expires_at);

            json!({
                "id": grant.id,
                "name": grant.name,
                "created_at": grant.created_at,
                "expires_at": token.map(|token| token.expires_at),
                "last_used_at": token.and_then(|token| token.last_used_at),
                "organizations": scope(
                    grant.organization_permission,
                    grant.organization_reach,
                    grant.organizations.iter().map(|organization| organization.name.clone()),
                    grant.managed_repositories.iter().map(|repository| repository.name.clone()),
                ),
                "teams": scope(
                    grant.team_permission,
                    grant.team_reach,
                    grant.teams.iter().map(|team| team.name.clone()),
                    grant.reviewed_repositories.iter().map(|repository| repository.name.clone()),
                ),
                "applications": scope(
                    grant.application_permission,
                    grant.application_reach,
                    grant.applications.iter().filter_map(|application| {
                        repositories
                            .get(&application.repository_revision_id)
                            .map(|repository| repository.name.clone())
                    }),
                    grant.applied_repositories.iter().map(|repository| repository.name.clone()),
                ),
            })
        })
        .collect();

    Ok(render_page(
        "Profile/Tokens/Index",
        lang::get!("Access tokens"),
        props! { tokens },
    ))
}

/// What a grant gives of one kind: the names of what it picked, resources or repositories,
/// depending on what it reaches.
fn scope(
    permission: Option<Permission>,
    reach: Reach,
    resources: impl Iterator<Item = String>,
    repositories: impl Iterator<Item = String>,
) -> Value {
    let mut picked: Vec<String> = match reach {
        Reach::All => Vec::new(),
        Reach::Picked => resources.collect(),
        Reach::Repositories => repositories.collect(),
    };
    picked.sort();

    json!({ "permission": permission, "reach": reach, "picked": picked })
}

/// The form for a new token, with what the user can give it access to.
pub async fn create(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let organizations: Vec<_> = Organization::with_member(&user)
        .order_by(Organization::name)
        .get()
        .await?
        .iter()
        .map(|organization| json!({ "id": organization.id, "name": organization.name }))
        .collect();

    let teams: Vec<_> = Team::with_member(&user)
        .with(Team::organization)
        .order_by(Team::name)
        .get()
        .await?
        .iter()
        .map(|team| json!({ "id": team.id, "name": team.name, "organization": team.organization.name }))
        .collect();

    let applications = Application::with_owner(&user)
        .order_by(Application::created_at.desc())
        .order_by(Application::id.desc())
        .get()
        .await?;
    let repositories = Application::repositories_of(&applications).await?;
    let applications: Vec<_> = applications
        .iter()
        .filter_map(|application| {
            let repository = repositories.get(&application.repository_revision_id)?;

            Some(json!({
                "id": application.id,
                "repository": repository.name,
                "organization": repository.organization.name,
                "created_at": application.created_at,
            }))
        })
        .collect();

    let repositories = json!({
        "organizations": repository_choices(Repository::managed_by(&user)).await?,
        "teams": repository_choices(Repository::with_member(&user)).await?,
        "applications": repository_choices(Repository::applied_to_by(&user)).await?,
    });

    Ok(render_page(
        "Profile/Tokens/Create",
        lang::get!("New access token"),
        props! { organizations, teams, applications, repositories },
    ))
}

async fn repository_choices(repositories: db::Builder<Repository>) -> laravel::Result<Vec<Value>> {
    Ok(repositories
        .with(Repository::organization)
        .order_by(Repository::name)
        .order_by(Repository::id)
        .get()
        .await?
        .iter()
        .map(|repository| {
            json!({
                "id": repository.id,
                "name": repository.name,
                "organization": repository.organization.name,
            })
        })
        .collect())
}

/// Creates a token, and answers with it: this is the only time it can be read. It isn't put in
/// the session, which would keep it on the server.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<NewAccessToken>,
) -> laravel::Result<Json<Value>> {
    // A token acts as its user, so making one takes proving it is them.
    confirmation::require(&session)?;
    check(&user, &input).await?;

    let expires_at = laravel::now().plus(input.lifetime.days().days()).timestamp();

    let (grant, token) = db::transaction(async |_| {
        // A pick holds what it picked until this ends. Leaving an organization or an application
        // doesn't wait for that when the pick is one of their repositories, so what gives the user
        // those is held here: before the user is, like whatever else holds both.
        Organization::query()
            .has_where(
                Organization::repositories,
                Repository::id.is_in(input.organizations.repositories()),
            )
            .shared_lock()
            .pluck(Organization::id)
            .await?;
        Application::with_owner(&user)
            .has_where(
                Application::repository_revision,
                RepositoryRevision::repository_id.is_in(input.applications.repositories()),
            )
            .shared_lock()
            .pluck(Application::id)
            .await?;

        user.locked().await?;
        AccessGrant::check_room_for_one_more(&user).await?;

        let grant = create!(AccessGrant {
            user: &user,
            name: &input.name,
            organization_permission: input.organizations.permission,
            organization_reach: input.organizations.reach,
            team_permission: input.teams.permission,
            team_reach: input.teams.reach,
            application_permission: input.applications.permission,
            application_reach: input.applications.reach,
        })
        .await?;

        grant.organizations().attach(input.organizations.picked()).await?;
        grant.teams().attach(input.teams.picked()).await?;
        grant.applications().attach(input.applications.picked()).await?;
        grant
            .managed_repositories()
            .attach(input.organizations.repositories())
            .await?;
        grant.reviewed_repositories().attach(input.teams.repositories()).await?;
        grant
            .applied_repositories()
            .attach(input.applications.repositories())
            .await?;

        // Again, now that all of it waits for this to end: whoever was removed from what they
        // picked since the first check must not keep the pick for when they come back.
        check(&user, &input).await?;

        let token = AccessToken::issue(&grant, expires_at).await?;

        Ok((grant, token))
    })
    .await?;

    let told = async {
        mail::to(&user)
            .queue(AccessTokenCreated::new(&grant, expires_at)?)
            .await?;

        Notice::AccessTokenCreated.flash()
    };

    // The token is only read in this answer: one that isn't given leaves nothing to revoke.
    if let Err(error) = told.await {
        grant.delete().await?;

        return Err(error);
    }

    Ok(Json(json!({ "token": token })))
}

/// Refuses a token that would give access to nothing, or to what isn't the user's.
async fn check(user: &User, input: &NewAccessToken) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    if input.organizations.permission.is_none()
        && input.teams.permission.is_none()
        && input.applications.permission.is_none()
    {
        errors.add(
            "organizations.permission",
            lang::get!("Give the token access to something: organisations, teams or applications."),
        );
    }

    let reaches_all = [&input.organizations, &input.teams, &input.applications]
        .iter()
        .any(|scope| scope.permission.is_some() && scope.reach == Reach::All);
    if reaches_all && input.lifetime.days() > Lifetime::MAX_DAYS_REACHING_ALL {
        errors.add(
            "lifetime",
            lang::get!("A token that reaches all of your organisations, teams or applications lasts 30 days at most."),
        );
    }

    for (kind, scope) in [
        ("organizations", &input.organizations),
        ("teams", &input.teams),
        ("applications", &input.applications),
    ] {
        if scope.permission.is_some() && scope.reach == Reach::Picked && scope.ids.is_empty() {
            errors.add(
                format!("{kind}.ids"),
                lang::get!("Pick at least one, or give access to all."),
            );
        }
        if scope.permission.is_some() && scope.reach == Reach::Repositories && scope.repository_ids.is_empty() {
            errors.add(
                format!("{kind}.repository_ids"),
                lang::get!("Pick at least one repository, or give access to all."),
            );
        }
    }

    for (kind, scope, theirs, refusal) in [
        (
            "organizations",
            &input.organizations,
            Repository::managed_by(user),
            lang::get!("Pick only repositories of organisations you belong to."),
        ),
        (
            "teams",
            &input.teams,
            Repository::with_member(user),
            lang::get!("Pick only repositories your teams review."),
        ),
        (
            "applications",
            &input.applications,
            Repository::applied_to_by(user),
            lang::get!("Pick only repositories you have applications on."),
        ),
    ] {
        if !all_among(scope.repositories(), theirs).await? {
            errors.add(format!("{kind}.repository_ids"), refusal);
        }
    }

    if !all_among(input.organizations.picked(), Organization::with_member(user)).await? {
        errors.add(
            "organizations.ids",
            lang::get!("Pick only organisations you belong to."),
        );
    }
    if !all_among(input.teams.picked(), Team::with_member(user)).await? {
        errors.add("teams.ids", lang::get!("Pick only teams you belong to."));
    }
    if !all_among(input.applications.picked(), Application::with_owner(user)).await? {
        errors.add("applications.ids", lang::get!("Pick only applications you own."));
    }

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// Whether everything picked is among theirs.
async fn all_among<M: Model<Key = Uuid>>(picked: &[Uuid], theirs: db::Builder<M>) -> laravel::Result<bool> {
    if picked.is_empty() {
        return Ok(true);
    }

    let found = theirs.filter(M::META.key.is_in(picked.iter().copied())).count().await?;

    Ok(found == picked.len() as u64)
}

/// Revokes the token: whatever uses it is refused from now on.
pub async fn destroy(Authenticated(user): Authenticated<User>, grant: AccessGrant) -> laravel::Result<Redirect> {
    user.authorize(AccessGrantPolicy::delete, &grant).await?;

    grant.delete().await?;

    Notice::AccessTokenRevoked.flash()?;

    Ok(redirect!(index))
}
