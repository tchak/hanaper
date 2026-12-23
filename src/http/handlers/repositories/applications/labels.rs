use laravel::db;
use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::invalid;

use super::ensure_of;
use crate::models::{Application, Repository, RepositoryLabel, User};
use crate::policies::ApplicationPolicy;

/// A label of the repository to put on the application.
#[laravel::input]
#[validate(authorize(ApplicationPolicy::review, route))]
pub struct PutLabel {
    #[validate(
        exists(
            RepositoryLabel::id,
            filter = RepositoryLabel::repository_id.eq(route::<Repository>()),
        ),
        label = "label",
    )]
    label_id: Uuid,
}

/// Puts a label on the application, whatever state it is in. One it already has stays where it is,
/// for two reviewers may put it on at once.
pub async fn store(
    repository: Repository,
    application: Application,
    Valid(input): Valid<PutLabel>,
) -> laravel::Result<Redirect> {
    ensure_of(&repository, &application).await?;

    match application.labels().attach_missing([input.label_id]).await {
        Err(error) if db::is_unique_violation(&error) => {}
        Err(error) if db::is_foreign_key_violation(&error) => {
            invalid!(label_id => lang::get!("This label no longer exists."))
        }
        attached => {
            attached?;
        }
    }

    Ok(Redirect::back())
}

/// Takes a label off the application. One it doesn't have is already off, for another reviewer may
/// have taken it off first.
pub async fn destroy(
    user: Authenticated<User>,
    repository: Repository,
    application: Application,
    repository_label: RepositoryLabel,
) -> laravel::Result<Redirect> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application).await?;

    if repository_label.repository_id != repository.id {
        return Err(laravel::abort(404));
    }

    application.labels().detach(&repository_label).await?;

    Ok(Redirect::back())
}
