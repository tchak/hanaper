pub mod closure;
pub mod publication;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, invalid};
use serde_json::json;

use crate::http::Notice;
use crate::http::handlers::organizations;
use crate::models::{Organization, Repository, RepositoryPath, RepositoryState, Slug, User};
use crate::policies::{OrganizationPolicy, RepositoryPolicy};

#[laravel::input]
#[validate(authorize(OrganizationPolicy::update, route("organization")))]
pub struct NewRepository {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(2000))]
    pub description: Option<String>,
    #[validate(required, Slug)]
    pub path: String,
}

#[laravel::input]
pub struct RepositoryChanges {
    #[validate(required, max_length(255))]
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

pub async fn create(user: Authenticated<User>, organization: Organization) -> laravel::Result<Page> {
    user.authorize(OrganizationPolicy::update, &organization).await?;

    Ok(inertia::render(
        "Organizations/Repositories/Create",
        props! { organization },
    ))
}

pub async fn store(organization: Organization, Valid(input): Valid<NewRepository>) -> laravel::Result<Redirect> {
    let NewRepository {
        name,
        description,
        path,
    } = input;

    if !RepositoryPath::is_available(&path, organization.id, None).await? {
        invalid!(path => "This path is already taken.");
    }

    // The repository, its draft revision and its path are created together or not at all.
    let repository = db::transaction(async |_| {
        let repository = create!(Repository {
            organization: &organization,
            name,
            description,
        })
        .await?;

        repository.change_draft_path(&path).await?;

        Ok(repository)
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

    let publication = repository.publication().await?;
    let can = json!({ "close": user.can(RepositoryPolicy::close, &repository).await? });

    Ok(inertia::render(
        "Organizations/Repositories/Show",
        props! {
            repository,
            organization => json!({ "id": organization.id, "name": organization.name }),
            // Without a team that has a member, a draft can't be published.
            has_reviewers => publication.has_reviewers,
            // Whether publishing would change the form applicants fill in.
            has_changes => !publication.changes.is_empty(),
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
        props! {
            path => repository.path().await?.slug,
            repository,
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

    Ok(redirect!(show, repository.organization_id, &repository))
}

pub async fn destroy(user: Authenticated<User>, repository: Repository) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::delete, &repository).await?;

    let organization_id = repository.organization_id;

    repository.delete_and_release_paths().await?;

    Notice::RepositoryDeleted.flash()?;

    Ok(redirect!(organizations::show, organization_id))
}
