pub mod answers;
pub mod fields;
pub mod rows;
pub mod submission;

use std::collections::{BTreeMap, HashSet};

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::Notice;
use crate::models::schema::{Audience, NodeId, NodeKind};
use crate::models::{
    Answers, Application, ApplicationChangeset, Form, OptionSet, Repository, RepositoryPath, RepositoryRevision,
    Schema, Team, User,
};
use crate::policies::{ApplicationPolicy, RepositoryPolicy};

const PER_PAGE: u64 = 25;

/// How many options a choice has at most to be shown whole, each with a radio or a checkbox. One
/// with more is searched as the applicant types.
const FEW_OPTIONS: usize = 7;

/// The user's applications, the latest first, a page at a time.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let applications = Application::with_owner(&user)
        .order_by(Application::created_at.desc())
        .order_by(Application::id.desc())
        .paginate(PER_PAGE)
        .await?;
    let repositories = Application::repositories_of(applications.items()).await?;

    let applications = applications.map(|application| {
        let repository = &repositories[&application.repository_revision_id];

        json!({
                "id": application.id,
                "state": application.state,
                "created_at": application.created_at,
            "repository": repository.name,
            "organization": repository.organization.name,
        })
    });

    Ok(inertia::render("Applications/Index", props! { applications }))
}

pub async fn show(Authenticated(user): Authenticated<User>, mut application: Application) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    application.load(Application::team).await?;

    let mut repository = application.repository().await?;
    repository.load(Repository::organization).await?;
    let can_submit = user.can(ApplicationPolicy::submit, &application).await?;
    let can_write = user.can(ApplicationPolicy::write, &application).await?;
    let schema = RepositoryRevision::query()
        .filter(RepositoryRevision::id.eq(application.repository_revision_id))
        .value(RepositoryRevision::schema)
        .await?
        .or_abort(404)?;
    // The owners are shown their draft until it is merged.
    let buffers: Vec<_> = ApplicationChangeset::open_draft_of(&application)
        .await?
        .into_iter()
        .collect();
    let answers = Answers::with_buffers(&application, &buffers).await?.on(&schema);

    // The teams the application can be submitted to.
    let teams: Vec<_> = if can_submit {
        repository
            .teams()
            .query()
            .order_by(Team::name)
            .order_by(Team::id)
            .get()
            .await?
            .iter()
            .map(|team| json!({ "id": team.id, "name": team.name }))
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Applications/Show",
        props! {
            application => json!({
                "id": application.id,
                "state": application.state,
                "created_at": application.created_at,
                "submitted_at": application.submitted_at,
                "team": application.team.as_ref().map(|team| &team.name),
            }),
            repository => json!({
                "name": repository.name,
                "description": repository.description,
                "accepts_applications": repository.accepts_applications(),
            }),
            organization => json!({ "name": repository.organization.name }),
            teams,
            form => json!({
                "nodes": schema.for_everyone(),
                "answers": answers_for_everyone(&answers, &schema),
                "listed": listed_options(&schema).await?,
                "few_options": FEW_OPTIONS,
                "max_rows": NodeKind::MAX_ROWS,
            }),
            can => json!({ "submit": can_submit, "write": can_write }),
        },
    ))
}

/// The answers to the fields for everyone, which their owners can see, by the field's id and, for
/// one in a repetition, its row's (`field:row`); and the live rows of each repetition, in their
/// order, with their positions.
fn answers_for_everyone(answers: &Form, schema: &Schema) -> Value {
    let everyone: HashSet<&NodeId> = schema
        .placed()
        .into_iter()
        .filter(|place| place.node.attributes.audience == Audience::Everyone)
        .map(|place| &place.node.id)
        .collect();

    let values: BTreeMap<String, _> = answers
        .values()
        .filter(|(field, _, _)| everyone.contains(field))
        .map(|(field, row, shown)| match row {
            Some(row) => (format!("{field}:{row}"), shown),
            None => (field.to_string(), shown),
        })
        .collect();
    let rows: BTreeMap<&NodeId, Vec<Value>> = everyone
        .iter()
        .filter(|id| !answers.rows(id).is_empty())
        .map(|id| {
            let rows = answers
                .rows(id)
                .iter()
                .map(|row| json!({ "id": row, "position": answers.position(row) }))
                .collect();

            (*id, rows)
        })
        .collect();

    json!({ "sequence": answers.sequence(), "values": values, "rows": rows })
}

/// All the options of the choices for everyone that leave few enough of them to an option set to
/// be shown whole, by the choice's id. Those a choice lists itself come with it.
async fn listed_options(schema: &Schema) -> laravel::Result<BTreeMap<&NodeId, Value>> {
    let sets = schema.option_sets();
    let summaries = OptionSet::summaries(sets).await?;
    let mut listed = BTreeMap::new();

    for place in schema.placed() {
        let node = place.node;
        let (Some(options), Some(set)) = (node.attributes.kind.options(), node.attributes.kind.option_set()) else {
            continue;
        };
        let few = summaries
            .get(&set)
            .is_some_and(|summary| summary.count as usize <= FEW_OPTIONS);

        if node.attributes.audience == Audience::Everyone && few {
            listed.insert(&node.id, json!(OptionSet::page(options, "", 1).await?.options));
        }
    }

    Ok(listed)
}

/// The page a repository's start link leads to, from which a user starts an application. An
/// alternative path leads to the canonical one, and not for good: it may be released later.
pub async fn create(user: Authenticated<User>, Params(slug): Params<String>) -> laravel::Result<Response> {
    let path = RepositoryPath::find_held(&slug).await?;
    let repository = path.repository.as_ref().expect("a path that is held has a repository");

    user.authorize(RepositoryPolicy::apply, repository).await?;

    if path.is_alternative() {
        return Ok(redirect!(create, repository.path().await?.slug).into_response());
    }

    Ok(inertia::render(
        "Applications/Create",
        props! {
            path => path.slug,
            accepts_applications => repository.accepts_applications(),
            repository => json!({
                "name": repository.name,
                "description": repository.description,
            }),
        },
    )
    .into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
) -> laravel::Result<Redirect> {
    let path = RepositoryPath::find_held(&slug).await?;
    let repository = path.repository.as_ref().expect("a path that is held has a repository");

    user.authorize(RepositoryPolicy::apply, repository).await?;

    let application = Application::start(repository, &user).await?;

    Notice::ApplicationStarted.flash()?;

    Ok(redirect!(show, &application))
}
