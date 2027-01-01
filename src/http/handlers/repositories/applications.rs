pub mod answers;
pub mod as_submitted;
pub mod assessment;
pub mod automatic_routing;
pub mod changesets;
pub mod correction;
pub mod decision;
pub mod handover;
pub mod labels;
pub mod pdf;
pub mod review;

use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::http::handlers::applications::{answers_for_reviewers, changed_answers};
use crate::http::{Notice, render_application_page};
use crate::models::{
    Answers, Application, ApplicationChangeset, ApplicationTable, ChangesetKind, Organization, Reader, Repository,
    RepositoryLabel, RepositoryView, Routed, Team, User, ViewColumn,
};
use crate::policies::{ApplicationPolicy, RepositoryPolicy};

/// How many applications the table shows at a time.
const PER_PAGE: u64 = 50;

#[laravel::query]
#[derive(Serialize)]
pub struct Shown {
    /// The view to show the applications in: the reviewer's first one when it is left out, or
    /// isn't one of theirs.
    view: Option<Uuid>,
}

/// Where the members of a repository's teams review the applications submitted to their own
/// teams, in the views each of them keeps of the table, a page at a time. The organization's
/// members manage the repository from `repositories::show`.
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
    let columns = view.columns.shown(&available);

    let applications = repository
        .applications()
        .filter(Application::submitted_to_team_of(&user))
        .with((
            Application::submitted_by,
            Application::team,
            Application::labels.query(RepositoryLabel::in_order_put_on),
        ))
        .order_by(Application::submitted_at.desc())
        .order_by(Application::id.desc())
        .paginate(PER_PAGE)
        .await?
        .appends(&shown);
    let mut lines = ApplicationTable::new(&schema, &columns)
        .lines(applications.items())
        .await?;
    let applications = applications.map(|application| {
        // The application's own line, then those of its rows.
        let mut lines = lines.remove(&application.id).unwrap_or_default().into_iter();
        let own = lines.next().map(|own| own.values).unwrap_or_default();

        json!({
            "id": application.id,
            "short_id": application.short_id,
            "state": application.state,
            "submitted_at": application.submitted_at,
            "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
            "team": application.team.as_ref().map(|team| &team.name),
            "labels": application.labels.iter().map(|marked| label(marked)).collect::<Vec<_>>(),
            "values": own,
            "rows": lines.collect::<Vec<_>>(),
        })
    });

    let moved = repository
        .applications_to_take_back(&user)
        .await?
        .with((Application::submitted_by, Application::team, Application::last_handover))
        .get()
        .await?;
    let mut moved: Vec<_> = moved
        .iter()
        .filter_map(|application| Some((application, application.last_handover.as_ref()?)))
        .collect();
    moved.sort_by_key(|(_, handover)| std::cmp::Reverse(handover.created_at));
    let moved: Vec<_> = moved
        .into_iter()
        .map(|(application, handover)| {
            json!({
                "id": application.id,
                "submitted_by": applicant(application),
                "team": application.team.as_ref().map(|team| &team.name),
                "undone_until": handover.undone_until(),
            })
        })
        .collect();

    Ok(render_application_page(
        "Repositories/Applications",
        lang::get!("Applications to :name", name = repository.name),
        &repository,
        props! {
            repository => json!({
                "id": repository.id,
                "short_id": repository.short_id,
                "name": repository.name,
                "description": repository.description,
                "state": repository.state,
            }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            applications,
            // Those the reviewer moved to another team a moment ago, for as long as they can undo it.
            moved,
            // What the forms the applications answer ask for, which the table has a column for.
            columns => schema.fillable_nodes(),
            views => views.iter().map(|view| json!({ "id": view.id, "name": view.name })).collect::<Vec<_>>(),
            view => json!({
                "id": view.id,
                "name": view.name,
                "columns": columns,
            }),
            has_history => repository.has_history(),
            can => json!({ "update": user.can(RepositoryPolicy::update, &repository).await? }),
        },
    ))
}

/// An application submitted to one of the reviewer's teams: its answers as they are now, on the
/// revision it answers, those to the fields for the reviewers only included.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    repository: Repository,
    application: Application,
) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::review, &application).await?;
    ensure_of(&repository, &application)?;

    page(&user, &repository, application, None).await
}

/// The page of an application for its reviewers. `assessment` is the review the user has open, as
/// `review_to_fill_in` gives it, when they fill in the fields for them only.
async fn page(
    user: &User,
    repository: &Repository,
    mut application: Application,
    assessment: Option<Value>,
) -> laravel::Result<Page> {
    application
        .load((
            Application::submitted_by,
            Application::team,
            Application::labels.query(RepositoryLabel::in_order_put_on),
        ))
        .await?;

    let teams = match application.can_be_handed_over() {
        true => {
            repository
                .teams_to_hand_over_to(&application)
                .order_by(Team::name)
                .order_by(Team::id)
                .get()
                .await?
        }
        false => Vec::new(),
    };
    let schema = application.schema().await?;
    let answers = Answers::main(&application).await?;
    let changed = changed_answers(&answers, &schema, Reader::Reviewer);
    let answers = answers.on(&schema);
    // Where its answers would take an application that was moved by hand.
    let automatic_team = match application.can_be_handed_over() && application.routed == Routed::Manually {
        true => match repository.route(&application, &schema, &answers).await? {
            Some(team) => Some(Team::find_or_fail(team).await?),
            None => None,
        },
        false => None,
    };

    let organization = Organization::find_or_fail(repository.organization_id).await?;
    // The review that is being filled in is one they have.
    let has_assessment = assessment.is_some()
        || ApplicationChangeset::open_of(&application, ChangesetKind::Review, user)
            .await?
            .is_some();
    let has_correction = application.can_be_corrected()
        && ApplicationChangeset::open_of(&application, ChangesetKind::ReviewerCorrection, user)
            .await?
            .is_some();

    Ok(render_application_page(
        "Repositories/Application",
        lang::get!("Application from :email", email = applicant(&application)),
        repository,
        props! {
            repository => json!({ "id": repository.id, "name": repository.name }),
            organization => json!({ "id": organization.id, "name": organization.name }),
            application => json!({
                "id": application.id,
                "short_id": application.short_id,
                "state": application.state,
                "submitted_at": application.submitted_at,
                "submitted_by": application.submitted_by.as_ref().map(|user| &user.email),
                "team": application.team.as_ref().map(|team| &team.name),
                "labels": application.labels.iter().map(|marked| label(marked)).collect::<Vec<_>>(),
                "changed_since_submitted": application.has_changed_since_submitted().await?,
            }),
            // Where the reviewer can move the application, and what tells its team.
            handover => json!({
                "teams": teams.iter().map(|team| json!({ "id": team.id, "name": team.name })).collect::<Vec<_>>(),
                "is_manual": application.routed == Routed::Manually,
                "automatic_team": automatic_team.map(|team| team.name),
            }),
            // What the reviewer can mark the application with.
            labels => RepositoryLabel::in_order(repository.labels())
                .get()
                .await?
                .iter()
                .map(label)
                .collect::<Vec<_>>(),
            form => json!({
                "nodes": schema.nodes(),
                "answers": answers_for_reviewers(&answers, &schema),
            }),
            // The answers whose earlier versions there are to show.
            changed,
            // Each change of its state and each changeset merged, the first first.
            history => application.history(Reader::Reviewer).await?,
            // What the reviewer has open of the fields for them only, while they fill them in.
            assessment,
            // Whether they have some, which nobody else sees until it is submitted.
            has_assessment,
            // Whether the reviewer has a correction open, which nobody else sees until it is sent.
            has_correction,
            // Where the reviewer can take the application from the state it is in.
            can => json!({
                "start_review": application.can_be_put_under_review(),
                "cancel_review": application.can_have_its_review_cancelled(),
                "decide": application.can_be_decided_on(),
                "reopen_review": application.can_be_reopened(),
                "correct": application.can_be_corrected(),
            }),
        },
    ))
}

/// The application is reached through the repository it was submitted to, and no other.
fn ensure_of(repository: &Repository, application: &Application) -> laravel::Result<()> {
    if application.repository_id != repository.id {
        return Err(laravel::abort(404));
    }

    Ok(())
}

/// The address of who submitted the application, which is loaded with it: the titles of its pages
/// name them.
fn applicant(application: &Application) -> &str {
    application.submitted_by.as_ref().map_or("", |user| &user.email)
}

/// Leaves the application as it is when another reviewer took it out of the state the page
/// showed, and says so on the page, loaded again.
fn changed_meanwhile() -> laravel::Result<Redirect> {
    Notice::ApplicationChangedMeanwhile.flash()?;

    Ok(Redirect::back())
}

fn label(label: &RepositoryLabel) -> Value {
    json!({ "id": label.id, "name": label.name, "color": label.color })
}
