pub mod promotion;

use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, invalid};
use serde_json::json;

use crate::http::{Notice, render_page};
use crate::models::{Organization, Repository, RepositoryPath, RepositoryPathState, Slug, Untaken, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route), rules = Self::rules)]
pub struct NewPath {
    #[validate(required, Slug)]
    path: String,
}

impl NewPath {
    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let repository: Repository = request.bound().await?;

        Ok(rules.field(
            "path",
            [Rule::custom(Untaken {
                organization_id: repository.organization_id,
                holder: None,
            })],
        ))
    }
}

/// The paths that lead to the repository, the form that adds one, and the paths its organization
/// has released, which the repository can take back.
pub async fn index(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let alternatives: Vec<_> = repository
        .paths()
        .filter(RepositoryPath::state.eq(RepositoryPathState::Active))
        .order_by(RepositoryPath::slug)
        .get()
        .await?
        .iter()
        .map(|path| json!({ "id": path.id, "slug": path.slug }))
        .collect();

    let released: Vec<_> = organization
        .paths()
        .filter(RepositoryPath::state.eq(RepositoryPathState::Released))
        .order_by(RepositoryPath::slug)
        .pluck(RepositoryPath::slug)
        .await?;

    Ok(render_page(
        "Repositories/Paths",
        lang::get!("Paths of :name", name = repository.name),
        props! {
            repository => json!({ "id": repository.id, "name": repository.name, "state": repository.state }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            path => repository.path().await?.slug,
            alternatives,
            released,
        },
    ))
}

pub async fn store(repository: Repository, Valid(input): Valid<NewPath>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        repository.locked().await?;

        if repository.paths().count().await? >= RepositoryPath::MAX_PER_REPOSITORY {
            invalid!(path => lang::get!("A repository can't have more than :max paths. Release one first.", max = RepositoryPath::MAX_PER_REPOSITORY));
        }

        repository.add_path(&input.path).await
    })
    .await?;

    Notice::PathAdded.flash()?;

    Ok(redirect!(index, &repository))
}

/// Releases the path: the repository no longer has it, and its organization keeps it.
pub async fn destroy(
    user: Authenticated<User>,
    repository: Repository,
    repository_path: RepositoryPath,
) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    repository.release(&repository_path).await?;

    Notice::PathReleased.flash()?;

    Ok(redirect!(index, &repository))
}
