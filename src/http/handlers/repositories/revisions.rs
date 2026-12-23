use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use crate::http::render_page;
use crate::models::{OptionSet, Organization, Repository, User};
use crate::policies::RepositoryPolicy;

/// The history of the form: what each publication of the repository changed of it, for its
/// managers and its reviewers.
pub async fn index(user: Authenticated<User>, repository: Repository) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::view_history, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let revisions = repository.history().await?;
    let named = revisions
        .iter()
        .flat_map(|revision| revision.changes.set_options_named())
        .collect();

    Ok(render_page(
        "Repositories/Revisions",
        lang::get!("History of the form of :name", name = repository.name),
        props! {
            repository => json!({ "id": repository.id, "name": repository.name, "state": repository.state }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            // The labels of the options that the conditions among the changes name, for those
            // an option set keeps: the changes tell those a choice lists itself.
            set_options => OptionSet::labels(&named).await?,
            revisions => revisions,
            // Whoever manages the repository came from where its form is built, and goes back there.
            can => json!({ "update": user.can(RepositoryPolicy::update, &repository).await? }),
        },
    ))
}
