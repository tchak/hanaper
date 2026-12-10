pub mod closure;
pub mod publication;
pub mod teams;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Organization, Repository, Team, User};
use crate::policies::{OrganizationPolicy, RepositoryPolicy};

#[laravel::input(fills = Repository)]
#[validate(authorize(OrganizationPolicy::update, route("organization")))]
pub struct NewRepository {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

#[laravel::input(fills = Repository)]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct RepositoryChanges {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

pub async fn create(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    Ok(inertia::render(
        "Organizations/Repositories/Create",
        props! { organization },
    ))
}

pub async fn store(organization: Organization, Valid(input): Valid<NewRepository>) -> laravel::Result<Redirect> {
    // The repository and its draft revision are created together or not at all.
    let repository = db::transaction(async |_| {
        create!(Repository {
            organization: &organization,
            ..input
        })
        .await
    })
    .await?;

    Ok(redirect!(show, &organization, &repository))
}

/// Where the organization's members manage a repository. Those who review its applications do it
/// from `repositories::show`.
pub async fn show(
    user: Authenticated<User>,
    organization: Organization,
    repository: Repository,
) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let teams = repository
        .teams()
        .query()
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?;

    let available_teams: Vec<_> = organization
        .teams()
        .filter(Team::id.is_not_in(teams.iter().map(|team| team.id)))
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?
        .iter()
        .map(|team| json!({ "id": team.id, "name": team.name }))
        .collect();

    let can = json!({
        "publish": user.can(RepositoryPolicy::publish, &repository).await?,
        "close": user.can(RepositoryPolicy::close, &repository).await?,
    });

    Ok(inertia::render(
        "Organizations/Repositories/Show",
        props! {
            repository,
            organization => json!({ "id": organization.id, "name": organization.name }),
            teams,
            available_teams,
            can,
        },
    ))
}

pub async fn edit(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let can = json!({ "delete": user.can(RepositoryPolicy::delete, &repository).await? });
    let has_applications = repository.has_applications().await?;

    Ok(inertia::render(
        "Organizations/Repositories/Edit",
        props! { repository, has_applications, can },
    ))
}

pub async fn update(mut repository: Repository, Valid(input): Valid<RepositoryChanges>) -> laravel::Result<Redirect> {
    update!(repository { ..input }).await?;

    Notice::RepositoryUpdated.flash()?;

    Ok(redirect!(show, repository.organization_id, &repository))
}

pub async fn destroy(user: Authenticated<User>, repository: Repository) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::delete, &repository).await?;

    let organization_id = repository.organization_id;

    repository.delete().await?;

    Notice::RepositoryDeleted.flash()?;

    Ok(redirect!(organizations::show, organization_id))
}
