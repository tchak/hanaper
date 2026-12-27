use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{answers_for_everyone, answers_for_reviewers};
use crate::http::render_application_page;
use crate::models::{Application, ApplicationChangeset, MergedChanges, Reader, Repository, User};
use crate::policies::ApplicationPolicy;

/// What a correction changed of the application, for its owners.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    application: Application,
    changeset: ApplicationChangeset,
) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    let changes = application
        .changes_merged_in(&changeset, Reader::Applicant)
        .await?
        .or_abort(404)?;
    let mut repository = application.repository().first_or_fail().await?;
    repository.load(Repository::organization).await?;

    Ok(render_application_page(
        "Applications/Changeset",
        lang::get!("Changes to :name", name = repository.name),
        &repository,
        props! {
            application => json!({ "id": application.id }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": repository.organization.name }),
            changes => changes_for(&changes, Reader::Applicant),
        },
    ))
}

/// What a merge changed, as its page takes it: its entry in the history, and the form with its
/// answers before and after, which the page compares.
pub(crate) fn changes_for(changes: &MergedChanges, reader: Reader) -> Value {
    let MergedChanges {
        entry,
        schema,
        before,
        after,
    } = changes;
    let answers = match reader {
        Reader::Applicant => answers_for_everyone,
        Reader::Reviewer => answers_for_reviewers,
    };

    json!({
        "entry": entry,
        "nodes": reader.pages_of(schema),
        "before": answers(before, schema),
        "after": answers(after, schema),
    })
}
