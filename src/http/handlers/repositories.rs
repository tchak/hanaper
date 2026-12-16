pub mod applications;
pub mod closure;
pub mod nodes;
pub mod option_import_preview;
pub mod option_imports;
pub mod paths;
pub mod publication;
pub mod revisions;
pub mod schema;
pub mod teams;
pub mod views;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, invalid};
use serde_json::json;

use crate::http::handlers::organizations;
use crate::http::{Notice, SingleLine};
use crate::models::{Application, Organization, Repository, RepositoryPath, RepositoryState, Slug, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
pub struct RepositoryChanges {
    #[validate(required, max_length(255), SingleLine)]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    /// The path of a draft, which can't be left without one. Once published, a repository changes
    /// paths from its paths page.
    #[validate(Slug)]
    pub path: Option<String>,
}

impl ValidatesRequest for RepositoryChanges {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        let repository: Repository = request.model("repository").await?;

        let Some(user) = request.user::<User>().await? else {
            return Ok(false);
        };

        user.authorize(RepositoryPolicy::update, &repository).await?;

        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let repository: Repository = request.model("repository").await?;

        Ok(match repository.state {
            RepositoryState::Draft => rules.field("path", [Rule::required()]),
            _ => rules,
        })
    }
}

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

/// Where the organization's members manage a repository. Those who only review its applications
/// are sent to them: see `applications::index`.
pub async fn show(user: Authenticated<User>, repository: Repository) -> laravel::Result<Response> {
    if !user.can(RepositoryPolicy::update, &repository).await? {
        user.authorize(RepositoryPolicy::view, &repository).await?;

        return Ok(redirect!(applications::index, &repository).into_response());
    }

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let publication = repository.publication().await?;
    let can = json!({ "close": user.can(RepositoryPolicy::close, &repository).await? });

    Ok(inertia::render(
        "Repositories/Show",
        props! {
            repository,
            organization => json!({ "id": organization.id, "name": organization.name }),
            // Without a team that has a member, a draft can't be published.
            has_reviewers => publication.has_reviewers,
            // Whether publishing would change the form applicants fill in.
            has_changes => !publication.changes.is_empty(),
            can,
        },
    )
    .into_response())
}

pub async fn edit(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let can = json!({ "delete": user.can(RepositoryPolicy::delete, &repository).await? });
    let has_applications = repository.has_applications().await?;

    Ok(inertia::render(
        "Repositories/Edit",
        props! {
            path => repository.path().await?.slug,
            repository,
            organization => json!({ "id": organization.id, "name": organization.name }),
            has_applications,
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

    if let Some(path) = &path
        && !RepositoryPath::is_available(path, repository.organization_id, Some(&repository)).await?
    {
        invalid!(path => "This path is already taken.");
    }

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
