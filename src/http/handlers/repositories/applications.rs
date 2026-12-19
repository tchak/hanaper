pub mod labels;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use serde_json::{Value, json};

use crate::http::handlers::applications::answers_for_everyone;
use crate::models::{
    Answers, Application, Organization, Repository, RepositoryLabel, RepositoryView, User, ViewColumn,
};
use crate::policies::{ApplicationPolicy, RepositoryPolicy};

#[laravel::query]
pub struct Shown {
    /// The view to show the applications in: the reviewer's first one when it is left out, or
    /// isn't one of theirs.
    view: Option<Uuid>,
}

/// Where the members of a repository's teams review the applications submitted to their own
/// teams, in the views each of them keeps of the table. The organization's members manage the
/// repository from `repositories::show`.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    Query(shown): Query<Shown>,
) -> laravel::Result<Page> {
    user.authorize(RepositoryPolicy::view, &repository).await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;

    let schema = repository.aggregate_schema().await?;
    let available = ViewColumn::available(&schema);

    let views = RepositoryView::of(&repository, &user).await?;
    let view = views
        .iter()
        .find(|view| Some(view.id) == shown.view)
        .or(views.first())
        .or_abort(404)?;

    let applications: Vec<_> = repository
        .applications()
        .filter(Application::submitted_to_team_of(&user))
        .with((
            Application::submitted_by,
            Application::team,
            Application::labels.query(RepositoryLabel::in_order_put_on),
        ))
        .order_by(Application::submitted_at.desc())
        .order_by(Application::id.desc())
        .get()
        .await?
        .iter()
        .map(|application| {
            json!({
                "id": application.id,
                "state": application.state,
                "submitted_at": application.submitted_at,
                "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
                "team": application.team.as_ref().map(|team| &team.name),
                "labels": application.labels.iter().map(|marked| label(marked)).collect::<Vec<_>>(),
            })
        })
        .collect();

    Ok(inertia::render(
        "Repositories/Applications",
        props! {
            repository => json!({
                "id": repository.id,
                "name": repository.name,
                "description": repository.description,
                "state": repository.state,
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            applications,
            // What the forms the applications answer ask for, which the table has a column for.
            columns => schema.fillable_nodes(),
            views => views.iter().map(|view| json!({ "id": view.id, "name": view.name })).collect::<Vec<_>>(),
            view => json!({
                "id": view.id,
                "name": view.name,
                "columns": view.columns.shown(&available),
            }),
            has_history => repository.has_history(),
            can => json!({ "update": user.can(RepositoryPolicy::update, &repository).await? }),
        },
    ))
}

/// An application submitted to one of the reviewer's teams: its answers as they are now, on the
/// revision it answers.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    mut application: Application,
) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::review, &application).await?;

    if application.repository().await?.id != repository.id {
        return Err(laravel::abort(404));
    }

    application
        .load((
            Application::submitted_by,
            Application::team,
            Application::labels.query(RepositoryLabel::in_order_put_on),
        ))
        .await?;

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let schema = application.schema().await?;
    let answers = Answers::main(&application).await?.on(&schema);

    Ok(inertia::render(
        "Repositories/Application",
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            application => json!({
                "id": application.id,
                "state": application.state,
                "submitted_at": application.submitted_at,
                "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
                "team": application.team.as_ref().map(|team| &team.name),
                "labels": application.labels.iter().map(|marked| label(marked)).collect::<Vec<_>>(),
            }),
            // What the reviewer can mark the application with.
            labels => RepositoryLabel::in_order(repository.labels())
                .get()
                .await?
                .iter()
                .map(label)
                .collect::<Vec<_>>(),
            form => json!({
                "nodes": schema.for_everyone(),
                "answers": answers_for_everyone(&answers, &schema),
            }),
        },
    ))
}

fn label(label: &RepositoryLabel) -> Value {
    json!({ "id": label.id, "name": label.name, "color": label.color })
}
