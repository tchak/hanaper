pub mod paths;
pub mod teams;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Application, Organization, Repository, Team, TeamMembership, User};
use crate::policies::RepositoryPolicy;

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

/// Where the members of a repository's teams review the applications submitted to their own
/// teams. The organization's members manage it from `organizations::repositories::show`.
pub async fn show(Authenticated(user): Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::view, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let applications: Vec<_> = repository
        .applications()
        .filter(Application::submitted_at.is_not_null())
        .has_where(
            Application::team,
            Team::memberships.exists_where(TeamMembership::user_id.eq(user.id)),
        )
        .with((Application::submitted_by, Application::team))
        .order_by(Application::submitted_at.desc())
        .order_by(Application::id.desc())
        .get()
        .await?
        .iter()
        .map(|application| {
            json!({
                "id": application.id,
                "submitted_at": application.submitted_at,
                "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
                "team": application.team.as_ref().map(|team| &team.name),
            })
        })
        .collect();

    Ok(inertia::render(
        "Repositories/Show",
        props! {
            repository => json!({
                "id": repository.id,
                "name": repository.name,
                "description": repository.description,
                "state": repository.state,
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            applications,
            can => json!({ "update": user.can(RepositoryPolicy::update, &repository).await? }),
        },
    ))
}
