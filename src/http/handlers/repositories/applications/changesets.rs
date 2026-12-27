use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use super::{applicant, ensure_of};
use crate::http::handlers::applications::changesets::changes_for;
use crate::http::render_application_page;
use crate::models::{Application, ApplicationChangeset, Organization, Reader, Repository, User};
use crate::policies::ApplicationPolicy;

/// What a correction or a review changed of the application, for its reviewers.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
    changeset: ApplicationChangeset,
) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application)?;

    let changes = application
        .changes_merged_in(&changeset, Reader::Reviewer)
        .await?
        .or_abort(404)?;
    application.load(Application::submitted_by).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    Ok(render_application_page(
        "Repositories/ApplicationChangeset",
        lang::get!(
            "Changes to the application from :email",
            email = applicant(&application)
        ),
        &repository,
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "name": organization.name }),
            application => json!({
                "id": application.id,
                "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
            }),
            changes => changes_for(&changes, Reader::Reviewer),
        },
    ))
}
