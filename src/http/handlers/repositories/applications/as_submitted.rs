use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::json;

use super::{applicant, ensure_of};
use crate::http::handlers::applications::answers_for_everyone;
use crate::http::render_application_page;
use crate::models::{Answers, Application, Organization, Repository, User};
use crate::policies::ApplicationPolicy;

/// The application as its owners submitted it, for the reviewers: main as of the merge of its
/// draft, on the revision it answered then. The fields for the reviewers only are left out, as
/// nobody was to answer them yet.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application)?;

    application.load(Application::submitted_by).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let schema = application.submitted_schema().await?.or_abort(404)?;
    let answers = Answers::as_of(&application, 1).await?.on(&schema);

    Ok(render_application_page(
        "Repositories/ApplicationAsSubmitted",
        lang::get!("Application from :email, as submitted", email = applicant(&application)),
        &repository,
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "name": organization.name }),
            application => json!({
                "id": application.id,
                "submitted_at": application.submitted_at,
                "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
            }),
            form => json!({
                "nodes": schema.for_everyone(),
                "answers": answers_for_everyone(&answers, &schema),
            }),
        },
    ))
}
