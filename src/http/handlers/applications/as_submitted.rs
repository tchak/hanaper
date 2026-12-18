use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::applications::{self, answers_for_everyone};
use crate::models::{Answers, Application, Repository, User};
use crate::policies::ApplicationPolicy;

/// The application as it was submitted: main as of the merge of its draft, on the revision it
/// answered then. What the application shows now can differ from it, once a publication moved it
/// to another revision.
pub async fn show(Authenticated(user): Authenticated<User>, application: Application) -> laravel::Result<Response> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    let Some(schema) = application.submitted_schema().await? else {
        return Ok(redirect!(applications::show, &application).into_response());
    };
    let answers = Answers::as_of(&application, 1).await?.on(&schema);

    let mut repository = application.repository().await?;
    repository.load(Repository::organization).await?;

    Ok(inertia::render(
        "Applications/AsSubmitted",
        props! {
            application => json!({ "id": application.id, "submitted_at": application.submitted_at }),
            repository => json!({ "name": repository.name }),
            organization => json!({ "name": repository.organization.name }),
            form => json!({
                "nodes": schema.for_everyone(),
                "answers": answers_for_everyone(&answers, &schema),
            }),
        },
    )
    .into_response())
}
