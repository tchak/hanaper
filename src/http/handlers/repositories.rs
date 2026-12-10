pub mod closure;
pub mod publication;
pub mod teams;

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Organization, Repository, Team, User};
use crate::policies::RepositoryPolicy;

#[laravel::input(fills = Repository)]
#[validate(authorize(RepositoryPolicy::update, route("repository")))]
pub struct RepositoryChanges {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let repositories: Vec<_> = Repository::with_member(&user)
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
                "description": repository.description,
                "state": repository.state,
                "organization": repository.organization.name,
            })
        })
        .collect();

    Ok(inertia::render("Repositories/Index", props! { repositories }))
}

pub async fn show(Authenticated(user): Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::view, &repository).await?;

    let can_update = user.can(RepositoryPolicy::update, &repository).await?;
    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let assigned = repository
        .teams()
        .query()
        .order_by(Team::name)
        .order_by(Team::id)
        .get()
        .await?;

    let mut teams = Vec::with_capacity(assigned.len());

    for team in &assigned {
        teams.push(json!({
            "id": team.id,
            "name": team.name,
            "description": team.description,
            // Someone who is here through one team can't open the others.
            "can_view": can_update || team.has_member(&user).await?,
        }));
    }

    let available_teams: Vec<_> = if can_update {
        organization
            .teams()
            .filter(Team::id.is_not_in(assigned.iter().map(|team| team.id)))
            .order_by(Team::name)
            .order_by(Team::id)
            .get()
            .await?
            .iter()
            .map(|team| json!({ "id": team.id, "name": team.name }))
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Repositories/Show",
        props! {
            repository,
            organization => json!({ "id": organization.id, "name": organization.name }),
            teams,
            available_teams,
            can => json!({
                "update": can_update,
                "publish": user.can(RepositoryPolicy::publish, &repository).await?,
                "close": user.can(RepositoryPolicy::close, &repository).await?,
            }),
        },
    ))
}

pub async fn edit(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let can = json!({ "delete": user.can(RepositoryPolicy::delete, &repository).await? });
    let has_applications = repository.has_applications().await?;

    Ok(inertia::render(
        "Repositories/Edit",
        props! { repository, has_applications, can },
    ))
}

pub async fn update(mut repository: Repository, Valid(input): Valid<RepositoryChanges>) -> laravel::Result<Redirect> {
    update!(repository { ..input }).await?;

    Notice::RepositoryUpdated.flash()?;

    Ok(redirect!(show, &repository))
}

pub async fn destroy(user: Authenticated<User>, repository: Repository) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::delete, &repository).await?;

    let organization_id = repository.organization_id;

    repository.delete().await?;

    Notice::RepositoryDeleted.flash()?;

    Ok(redirect!(organizations::show, organization_id))
}
