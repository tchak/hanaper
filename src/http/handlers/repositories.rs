pub mod nodes;
pub mod paths;
pub mod revisions;
pub mod schema;
pub mod teams;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Application, Organization, Repository, User};
use crate::policies::RepositoryPolicy;

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let repositories: Vec<_> = Repository::with_member(&user)
        .with(Repository::organization)
        .with_count(
            Repository::applications
                .query(|applications| applications.filter(Application::submitted_to_team_of(&user))),
        )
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
                "applications_count": repository.applications.count(),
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
        .filter(Application::submitted_to_team_of(&user))
        .with((Application::submitted_by, Application::team))
        .order_by(Application::submitted_at.desc())
        .order_by(Application::id.desc())
        .get()
        .await?
        .iter()
        .map(|application| {
            json!({
                "id": application.id,
                "state": application.state,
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
            // What the forms the applications answer ask for, which the table has a column for.
            columns => repository.aggregate_schema().await?.fillable_nodes(),
            has_history => repository.has_history(),
            can => json!({ "update": user.can(RepositoryPolicy::update, &repository).await? }),
        },
    ))
}
