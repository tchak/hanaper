use laravel::db;
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::{Notice, SingleLine, render_page};
use crate::models::{LabelColor, Organization, Repository, RepositoryLabel, User};
use crate::policies::RepositoryPolicy;

#[laravel::input]
#[validate(authorize(RepositoryPolicy::update, route))]
pub struct LabelDetails {
    #[validate(required, max_length(50), SingleLine)]
    name: String,
    #[validate(required)]
    color: LabelColor,
}

/// The labels the repository's reviewers mark its applications with, and the form that adds one.
pub async fn index(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let labels: Vec<_> = RepositoryLabel::in_order(repository.labels())
        .with_count(RepositoryLabel::applications)
        .get()
        .await?
        .iter()
        .map(|label| {
            json!({
                "id": label.id,
                "name": label.name,
                "color": label.color,
                "applications_count": label.applications.count(),
            })
        })
        .collect();

    Ok(render_page(
        "Repositories/Labels",
        lang::get!("Labels of :name", name = repository.name),
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            labels,
            limit => RepositoryLabel::LIMIT,
        },
    ))
}

pub async fn store(repository: Repository, Valid(input): Valid<LabelDetails>) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        repository.locked().await?;

        if repository.labels().count().await? >= RepositoryLabel::LIMIT as u64 {
            invalid!(name => lang::get!("A repository can't have more than :max labels. Delete one first.", max = RepositoryLabel::LIMIT));
        }

        if RepositoryLabel::is_taken(&repository, &input.name, None).await? {
            return name_is_taken();
        }

        create!(RepositoryLabel {
            repository: &repository,
            name: input.name,
            color: input.color,
        })
        .await
        .or_else(|error| match db::is_unique_violation(&error) {
            // Postgres doesn't lowercase every letter as Rust does.
            true => name_is_taken(),
            false => Err(error),
        })
    })
    .await?;

    Notice::LabelAdded.flash()?;

    Ok(redirect!(index, &repository))
}

pub async fn update(
    repository: Repository,
    mut repository_label: RepositoryLabel,
    Valid(input): Valid<LabelDetails>,
) -> laravel::Result<Redirect> {
    db::transaction(async |_| {
        repository.locked().await?;

        if RepositoryLabel::is_taken(&repository, &input.name, Some(&repository_label)).await? {
            return name_is_taken();
        }

        update!(repository_label {
            name: input.name,
            color: input.color,
        })
        .await
        .or_else(|error| match db::is_unique_violation(&error) {
            // Postgres doesn't lowercase every letter as Rust does.
            true => name_is_taken(),
            false => Err(error),
        })
    })
    .await?;

    Notice::LabelUpdated.flash()?;

    Ok(redirect!(index, &repository))
}

/// Deletes the label, which the applications marked with it lose.
pub async fn destroy(
    user: Authenticated<User>,
    repository: Repository,
    repository_label: RepositoryLabel,
) -> laravel::Result<Redirect> {
    user.authorize(RepositoryPolicy::update, &repository).await?;

    repository_label.delete().await?;

    Notice::LabelDeleted.flash()?;

    Ok(redirect!(index, &repository))
}

fn name_is_taken<T>() -> laravel::Result<T> {
    invalid!(name => lang::get!("The repository already has a label with this name."))
}
