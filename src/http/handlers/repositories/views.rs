pub mod export;

use laravel::db;
use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};

use crate::http::handlers::repositories;
use crate::http::{Notice, SingleLine};
use crate::models::{Repository, RepositoryView, User, ViewColumn, ViewColumns};
use crate::policies::{RepositoryPolicy, RepositoryViewPolicy};

#[laravel::input]
#[validate(authorize(RepositoryPolicy::view, route))]
pub struct NewView {
    #[validate(required, max_length(50), SingleLine)]
    name: String,
}

/// What a reviewer changes of a view: only what is sent is changed.
#[laravel::input]
#[validate(authorize(RepositoryViewPolicy::update, route))]
pub struct ViewChanges {
    #[validate(required, max_length(50), SingleLine)]
    name: Sometimes<String>,
    /// The columns the view is to show, each by its name: see `ViewColumn`.
    #[validate(bail, max_items(1_000), distinct)]
    columns: Sometimes<Vec<String>>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    Valid(input): Valid<NewView>,
) -> laravel::Result<Redirect> {
    let view = db::transaction(async |_| {
        user.locked().await?;

        if RepositoryView::of(&repository, &user).await?.len() >= RepositoryView::LIMIT {
            invalid!(name => lang::get!("You have as many views of this repository as it takes. Delete one first."));
        }

        RepositoryView::add(&repository, &user, &input.name).await
    })
    .await?;

    Notice::ViewAdded.flash()?;

    Ok(shown(&repository, &view))
}

pub async fn update(
    repository: Repository,
    mut repository_view: RepositoryView,
    Valid(input): Valid<ViewChanges>,
) -> laravel::Result<Redirect> {
    if let Some(names) = input.columns.present() {
        let available = ViewColumn::available(&repository.aggregate_schema().await?);

        let Some(columns) = ViewColumns::chosen(names, &available) else {
            invalid!(columns => lang::get!("Choose columns of the applications table."));
        };

        update!(repository_view { columns }).await?;
    }

    // Showing or hiding a column is its own confirmation: the table changes under the menu.
    if let Some(name) = input.name.present() {
        update!(repository_view { name }).await?;

        Notice::ViewRenamed.flash()?;
    }

    // The page the view was changed from, which may not be the first of its table.
    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    repository_view: RepositoryView,
) -> laravel::Result<Redirect> {
    user.authorize(RepositoryViewPolicy::delete, &repository_view).await?;

    repository_view.delete_unless_last(&user).await?;

    Notice::ViewDeleted.flash()?;

    Ok(redirect!(repositories::applications::index, &repository))
}

/// The repository's applications, in the view.
fn shown(repository: &Repository, view: &RepositoryView) -> Redirect {
    redirect!(repositories::applications::index, repository).with_query([("view", view.id.to_string())])
}
