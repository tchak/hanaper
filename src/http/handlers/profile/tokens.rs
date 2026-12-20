use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::{Notice, SingleLine};
use crate::mail::AccessTokenCreated;
use crate::models::{AccessGrant, AccessToken, Application, Organization, Permission, Team, User};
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
    /// A token acts as its user, so it takes their password to make one.
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required)]
    lifetime: Lifetime,
    organizations: Scope,
    teams: Scope,
    applications: Scope,
}

/// What a token may do with one kind of resource.
#[laravel::input]
pub struct Scope {
    permission: Option<Permission>,
    /// Every one of the user's, those that come later included, rather than those in `ids`.
    #[serde(default)]
    all: bool,
    #[validate(distinct, max_items(200))]
    ids: Vec<Uuid>,
}

impl Scope {
    /// The resources picked, when the token is given some of them only.
    fn picked(&self) -> &[Uuid] {
        if self.permission.is_some() && !self.all {
            &self.ids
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
                    grant.all_organizations,
                    grant.organizations.iter().map(|organization| organization.name.clone()),
                ),
                "teams": scope(
                    grant.team_permission,
                    grant.all_teams,
                    grant.teams.iter().map(|team| team.name.clone()),
                ),
                "applications": scope(
                    grant.application_permission,
                    grant.all_applications,
                    grant.applications.iter().filter_map(|application| {
                        repositories
                            .get(&application.repository_revision_id)
                            .map(|repository| repository.name.clone())
                    }),
                ),
            })
        })
        .collect();

    Ok(inertia::render("Profile/Tokens/Index", props! { tokens }))
}

fn scope(permission: Option<Permission>, all: bool, picked: impl Iterator<Item = String>) -> Value {
    let mut picked: Vec<String> = picked.collect();
    picked.sort();

    json!({ "permission": permission, "all": all, "picked": picked })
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

    Ok(inertia::render(
        "Profile/Tokens/Create",
        props! { organizations, teams, applications },
    ))
}

/// Creates a token, and answers with it: this is the only time it can be read. It isn't put in
/// the session, which would keep it on the server.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewAccessToken>,
) -> laravel::Result<Json<Value>> {
    check(&user, &input).await?;

    let expires_at = laravel::now().plus(input.lifetime.days().days()).timestamp();

    let (grant, token) = db::transaction(async |_| {
        user.locked().await?;
        AccessGrant::check_room_for_one_more(&user).await?;

        let grant = create!(AccessGrant {
            user: &user,
            name: &input.name,
            organization_permission: input.organizations.permission,
            all_organizations: input.organizations.all,
            team_permission: input.teams.permission,
            all_teams: input.teams.all,
            application_permission: input.applications.permission,
            all_applications: input.applications.all,
        })
        .await?;

        grant.organizations().attach(input.organizations.picked()).await?;
        grant.teams().attach(input.teams.picked()).await?;
        grant.applications().attach(input.applications.picked()).await?;

        let token = AccessToken::issue(&grant, expires_at).await?;

        Ok((grant, token))
    })
    .await?;

    mail::to(&user)
        .queue(AccessTokenCreated::new(&grant, expires_at)?)
        .await?;

    Notice::AccessTokenCreated.flash()?;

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
            "Give the token access to something: organisations, teams or applications.",
        );
    }

    for (kind, scope) in [
        ("organizations", &input.organizations),
        ("teams", &input.teams),
        ("applications", &input.applications),
    ] {
        if scope.permission.is_some() && !scope.all && scope.ids.is_empty() {
            errors.add(format!("{kind}.ids"), "Pick at least one, or give access to all.");
        }
    }

    let picked = &input.organizations.picked();
    if !picked.is_empty()
        && Organization::with_member(user)
            .filter(Organization::id.is_in(picked.iter().copied()))
            .count()
            .await?
            != picked.len() as u64
    {
        errors.add("organizations.ids", "Pick only organisations you belong to.");
    }

    let picked = &input.teams.picked();
    if !picked.is_empty()
        && Team::with_member(user)
            .filter(Team::id.is_in(picked.iter().copied()))
            .count()
            .await?
            != picked.len() as u64
    {
        errors.add("teams.ids", "Pick only teams you belong to.");
    }

    let picked = &input.applications.picked();
    if !picked.is_empty()
        && Application::with_owner(user)
            .filter(Application::id.is_in(picked.iter().copied()))
            .count()
            .await?
            != picked.len() as u64
    {
        errors.add("applications.ids", "Pick only applications you own.");
    }

    if errors.is_empty() { Ok(()) } else { Err(errors.into()) }
}

/// Revokes the token: whatever uses it is refused from now on.
pub async fn destroy(Authenticated(user): Authenticated<User>, grant: AccessGrant) -> laravel::Result<Redirect> {
    user.authorize(AccessGrantPolicy::delete, &grant).await?;

    grant.delete().await?;

    Notice::AccessTokenRevoked.flash()?;

    Ok(redirect!(index))
}
