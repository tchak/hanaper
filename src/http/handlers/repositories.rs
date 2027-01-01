pub mod applications;
pub mod closing;
pub mod closure;
pub mod default_team;
pub mod duplicate;
pub mod labels;
pub mod nodes;
pub mod option_import_preview;
pub mod option_imports;
pub mod paths;
pub mod publication;
pub mod revisions;
pub mod schema;
pub mod submission;
pub mod teams;
pub mod views;

use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules};
use serde_json::json;

use crate::http::handlers::organizations;
use crate::http::{NoAddress, Notice, SingleLine, render_page};
use crate::models::{Application, Organization, Repository, RepositoryState, Slug, Untaken, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route), rules = Self::rules)]
pub struct RepositoryChanges {
    #[validate(required, max_length(255), SingleLine, NoAddress)]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    /// The path of a draft, which can't be left without one. Once published, a repository changes
    /// paths from its paths page.
    #[validate(Slug)]
    pub path: Option<String>,
}

impl RepositoryChanges {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let repository: Repository = request.bound().await?;

        Ok(match repository.state {
            RepositoryState::Draft => rules.field(
                "path",
                [
                    Rule::required(),
                    Rule::custom(Untaken {
                        organization_id: repository.organization_id,
                        holder: Some(repository),
                    }),
                ],
            ),
            _ => rules,
        })
    }
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let repositories: Vec<_> = Repository::with_member(&user)
        .with(Repository::organization)
        .with_count_where(Repository::applications, Application::submitted_to_team_of(&user))
        .order_by(Repository::name)
        .order_by(Repository::id)
        .get()
        .await?
        .iter()
        .map(|repository| {
            json!({
                "id": repository.id,
                "short_id": repository.short_id,
                "name": repository.name,
                "description": repository.description,
                "state": repository.state,
                "organization": repository.organization.name,
                "applications_count": repository.applications.count(),
            })
        })
        .collect();

    Ok(render_page(
        "Repositories/Index",
        lang::get!("Repositories"),
        props! { repositories },
    ))
}

/// Where the organization's members manage a repository. Those who only review its applications
/// are sent to them: see `applications::index`.
pub async fn show(user: Authenticated<User>, repository: Repository) -> laravel::Result<Response> {
    if !user.can(RepositoryPolicy::update, &repository).await? {
        user.authorize(RepositoryPolicy::view, &repository).await?;

        return Ok(redirect!(applications::index, &repository).into_response());
    }

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let has_reviewers = repository.has_reviewers().await?;
    let has_changes = repository.has_changes().await?;
    let can = json!({ "close": user.can(RepositoryPolicy::close, &repository).await? });

    Ok(render_page(
        "Repositories/Show",
        &repository.name,
        props! {
            repository,
            organization => json!({ "id": organization.id, "name": organization.name }),
            // Without a default team that has a member, a draft can't be published.
            has_reviewers,
            // Whether publishing would change the form applicants fill in.
            has_changes,
            can,
        },
    )
    .into_response())
}

pub async fn edit(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let can = json!({ "delete": user.can(RepositoryPolicy::delete, &repository).await? });
    let has_applications = repository.has_applications_to_keep().await?;
    let tests_count = repository.tests_count().await?;

    Ok(render_page(
        "Repositories/Edit",
        lang::get!("Edit repository"),
        props! {
            path => repository.path().await?.slug,
            repository,
            organization => json!({ "id": organization.id, "name": organization.name }),
            // Those that keep it from being deleted, which the tests of a draft don't.
            has_applications,
            tests_count,
            can,
        },
    ))
}

pub async fn update(mut repository: Repository, Valid(input): Valid<RepositoryChanges>) -> laravel::Result<Redirect> {
    let RepositoryChanges {
        name,
        description,
        path,
    } = input;

    let path = path.filter(|_| repository.state == RepositoryState::Draft);

    db::transaction(async |_| {
        update!(repository { name, description }).await?;

        match &path {
            Some(path) => repository.change_draft_path(path).await,
            None => Ok(()),
        }
    })
    .await?;

    Notice::RepositoryUpdated.flash()?;

    Ok(redirect!(show, &repository))
}

pub async fn destroy(user: Authenticated<User>, repository: Repository) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::delete, &repository).await?;

    let organization_id = repository.organization_id;

    repository.delete_and_release_paths().await?;

    Notice::RepositoryDeleted.flash()?;

    Ok(redirect!(organizations::show, organization_id))
}
