pub mod answers;
pub mod changesets;
pub mod correction;
pub mod duplicate;
pub mod fields;
pub mod invitations;
pub mod owners;
pub mod ownerships;
pub mod pdf;
pub mod rows;
pub mod statistics;
pub mod submission;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use laravel::auth::{Auth, MustVerifyEmail};
use laravel::inertia::{Page, props};
use laravel::lang;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::sessions;
use crate::http::{Notice, render_application_page, render_page};
use crate::models::schema::{Audience, ChoiceOption, NodeId, NodeKind};
use crate::models::{
    Answers, Application, ApplicationChangeset, ApplicationInvitation, ChangesetKind, Form, LinkAnswers, OptionSet,
    Overlay, Reader, Repository, RepositoryPath, RowId, Schema, Shown, User, retention,
};
use crate::policies::{ApplicationPolicy, RepositoryPolicy};

const PER_PAGE: u64 = 25;

/// How many options a choice has at most to be shown whole, each with a radio or a checkbox. One
/// with more is searched as the applicant types.
const FEW_OPTIONS: usize = 7;

/// The user's applications, the latest first, a page at a time, and the invitations to own one
/// that wait for them.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let applications = Application::with_owner(&user)
        .with(Application::repository.with(Repository::organization))
        .order_by(Application::created_at.desc())
        .order_by(Application::id.desc())
        .paginate(PER_PAGE)
        .await?;

    let applications = applications.map(|application| {
        let repository = &application.repository;

        json!({
                "id": application.id,
                "short_id": application.short_id,
                "state": application.state,
                "created_at": application.created_at,
                "is_test": repository.takes_tests(),
            "repository": repository.name,
            "organization": repository.organization.name,
        })
    });

    let invitations = ApplicationInvitation::waiting_for(&user)
        .with((
            ApplicationInvitation::application.with(Application::repository.with(Repository::organization)),
            ApplicationInvitation::invited_by,
        ))
        .order_by(ApplicationInvitation::created_at)
        .order_by(ApplicationInvitation::id)
        .get()
        .await?;

    let invitations: Vec<_> = invitations
        .iter()
        .map(|invitation| {
            let repository = &invitation.application.repository;

            json!({
                "id": invitation.id,
                "application_id": invitation.application_id,
                "expires_at": invitation.expires_at,
                "invited_by": invitation.invited_by.as_ref().map(|inviter| &inviter.email),
                "repository": repository.name,
                "organization": repository.organization.name,
            })
        })
        .collect();

    Ok(render_page(
        "Applications/Index",
        lang::get!("Applications"),
        props! { applications, invitations },
    ))
}

pub async fn show(Authenticated(user): Authenticated<User>, mut application: Application) -> laravel::Result<Page> {
    user.authorize(ApplicationPolicy::view, &application).await?;

    application.load(Application::team).await?;

    let mut repository = application.repository().first_or_fail().await?;
    repository.load(Repository::organization).await?;
    // What `ApplicationPolicy::submit` allows an owner, which the user is.
    let can_write = application.can_be_submitted();
    let can_submit = can_write && repository.accepts_submissions();
    let schema = application.schema().await?;
    // The owners are shown their draft until it is submitted, and main once it is merged.
    let (answers, expires_at) = match application.can_be_submitted() {
        true => {
            let draft = ApplicationChangeset::draft_of(&application).await?;

            (
                Overlay::of(&application, &draft, &schema).await?.answers_to_edit(),
                Some(retention::expiry_of(&application, &draft).await?),
            )
        }
        false => (Answers::main(&application).await?, None),
    };
    let changed = changed_answers(&answers, &schema, Reader::Applicant);
    let answers = answers.on(&schema);
    let has_correction = application.can_be_corrected()
        && ApplicationChangeset::open_of(&application, ChangesetKind::OwnerCorrection, &user)
            .await?
            .is_some();
    let reason = application.decision_reason().await?;
    let can_duplicate = user.can(ApplicationPolicy::duplicate, &application).await?;

    Ok(render_application_page(
        "Applications/Show",
        &repository.name,
        &repository,
        props! {
            application => json!({
                "id": application.id,
                "short_id": application.short_id,
                "state": application.state,
                "created_at": application.created_at,
                "submitted_at": application.submitted_at,
                // Until when a draft is kept, if nobody writes to it.
                "expires_at": expires_at,
                "team": application.team.as_ref().map(|team| &team.name),
            }),
            repository => json!({
                "name": repository.name,
                "description": repository.description,
                "accepts_applications": repository.accepts_applications(),
                // A closed repository may still take the drafts it has.
                "accepts_submissions": repository.accepts_submissions(),
                // Until when a draft can be submitted, when the repository is to close.
                "submission_deadline": repository
                    .submission_deadline()
                    .filter(|_| application.can_be_submitted()),
                // Without a default team, a draft has nobody to be submitted to.
                "has_default_team": repository.default_team_id.is_some(),
                // Whether its owners can still correct an application they submitted.
                "allows_corrections": repository.allows_corrections(),
            }),
            organization => json!({ "name": repository.organization.name }),
            // Without a confirmed address, a draft is filled in but not submitted.
            has_confirmed_email => user.has_verified_email(),
            form => form_to_fill_in(&answers, &schema).await?,
            // The answers whose earlier versions there are to show.
            changed,
            // How its review ended.
            decision => application.decided_at.map(|decided_at| json!({
                "state": application.state,
                "decided_at": decided_at,
                "reason": reason,
            })),
            // Each change of its state and each correction sent, the first first.
            history => application.history(Reader::Applicant).await?,
            // Whether the user has a correction open, which the reviewers don't see until it is sent.
            has_correction => has_correction,
            can => json!({
                "submit": can_submit,
                "write": can_write,
                "correct": application.can_be_corrected(),
                "duplicate": can_duplicate,
            }),
        },
    ))
}

/// The form as its page takes it: the nodes for everyone, their answers, and the options of the
/// choices that are shown whole.
pub(crate) async fn form_to_fill_in(answers: &Form, schema: &Schema) -> laravel::Result<Value> {
    Ok(json!({
        "nodes": schema.for_everyone(),
        "answers": answers_for_everyone(answers, schema),
        "listed": listed_options(schema, Audience::Everyone).await?,
        "few_options": FEW_OPTIONS,
        "max_rows": NodeKind::MAX_ROWS,
    }))
}

/// Writes to what the editor has open of the kind, which for an owner is the draft until the
/// application is submitted. `sequence` is that of main as the page that sends the write was shown
/// it, if it says: 0 is a draft's. When nothing is open any longer, the page is told why once it is
/// loaded again: another tab or another owner submitted the draft, or what was open was sent,
/// discarded, or ended by the start of a review. It is told so too when a publication took what it
/// wrote to off the form, which is a 410.
pub(crate) async fn write_to_open<T>(
    application: &Application,
    kind: ChangesetKind,
    editor: &User,
    sequence: Option<i32>,
    write: impl AsyncFnOnce(ApplicationChangeset) -> laravel::Result<T>,
) -> laravel::Result<T> {
    let written = async {
        let open = ApplicationChangeset::open_to(application, kind, editor)
            .await?
            .ok_or_else(|| laravel::abort_with(409, lang::get!("This application can no longer be written to.")))?;

        write(open).await
    }
    .await;

    if let Err(refusal) = &written {
        let current = application.fresh().await?.or_abort(404)?;

        if ApplicationChangeset::open_to(&current, kind, editor).await?.is_none() {
            match (kind, sequence) {
                (ChangesetKind::Review, _) => Notice::AssessmentClosedMeanwhile.flash()?,
                (_, Some(0)) => Notice::SubmittedMeanwhile.flash()?,
                _ => Notice::CorrectionClosedMeanwhile.flash()?,
            }
        } else if refusal.status() == StatusCode::GONE {
            Notice::FormChangedMeanwhile.flash()?;
        }
    }

    written
}

/// What a reviewer answers the fields for them only with, as their page takes it: main with what
/// their review changes over it, what it is held against, and the options of the choices that are
/// shown whole.
pub(crate) async fn review_to_fill_in(
    application: &Application,
    review: &ApplicationChangeset,
) -> laravel::Result<Value> {
    let schema = application.schema().await?;
    let overlay = Overlay::of(application, review, &schema).await?;

    Ok(json!({
        "id": review.id,
        "answers": answers_for_reviewers(&overlay.form(), &schema),
        "main": answers_for_reviewers(&overlay.main(), &schema),
        "conflicts": overlay.conflicts(),
        "listed": listed_options(&schema, Audience::Reviewers).await?,
        "few_options": FEW_OPTIONS,
        "max_rows": NodeKind::MAX_ROWS,
    }))
}

/// The answers to the fields for everyone, which their owners can see, by the field's id and, for
/// one in a repetition, its row's (`field:row`); and the live rows of each repetition, in their
/// order, with their positions.
pub(crate) fn answers_for_everyone(answers: &Form, schema: &Schema) -> Value {
    let everyone: HashSet<&NodeId> = schema
        .placed()
        .into_iter()
        .filter(|place| place.node.attributes.audience == Audience::Everyone)
        .map(|place| &place.node.id)
        .collect();

    answers_to(answers, &everyone)
}

/// The answers as `answers_for_everyone` gives them, with those to the fields for the reviewers
/// only, which the owners never see.
pub(crate) fn answers_for_reviewers(answers: &Form, schema: &Schema) -> Value {
    let all = schema.placed().into_iter().map(|place| &place.node.id).collect();

    answers_to(answers, &all)
}

/// The answers the reader sees that were changed since the application was submitted, by the keys of
/// `answers_for_everyone`. Those to the fields for the reviewers only all count: the applicant gave
/// none, so what fills one in on submission is something to tell.
pub(crate) fn changed_answers(answers: &Answers, schema: &Schema, reader: Reader) -> BTreeSet<String> {
    let audiences: HashMap<&NodeId, Audience> = schema
        .placed()
        .into_iter()
        .map(|place| (&place.node.id, place.node.attributes.audience))
        .filter(|(_, audience)| reader.reads(*audience))
        .collect();

    let audience_of = |field: &NodeId| audiences.get(field).copied();

    [(Audience::Everyone, 1), (Audience::Reviewers, 0)]
        .into_iter()
        .flat_map(|(audience, sequence)| {
            answers
                .changed_since(sequence)
                .filter(move |(field, _)| audience_of(field) == Some(audience))
        })
        .map(|(field, row)| key_of(field, row))
        .collect()
}

fn key_of(field: &NodeId, row: Option<&RowId>) -> String {
    match row {
        Some(row) => format!("{field}:{row}"),
        None => field.to_string(),
    }
}

fn answers_to(answers: &Form, nodes: &HashSet<&NodeId>) -> Value {
    let by_key = |(field, row, shown)| (key_of(field, row), shown);
    let values: BTreeMap<String, &Shown> = answers
        .values()
        .filter(|(field, _, _)| nodes.contains(field))
        .map(by_key)
        .collect();
    let filled: BTreeMap<String, &Shown> = answers
        .filled()
        .filter(|(field, _, _)| nodes.contains(field))
        .map(by_key)
        .collect();
    let rows: BTreeMap<&NodeId, Vec<Value>> = nodes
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

    let mut sent = json!({
        // Tells a page that is loaded again from one the browser's history brings back, which the
        // sequence doesn't: that of a draft is always 0. See `mark_saved_at`.
        "read_at": answers.read_at().as_millisecond(),
        "sequence": answers.sequence(),
        "values": values,
        "rows": rows,
    });

    // What a choice filled fields in with, for those customised since to go back to it.
    if !filled.is_empty() {
        sent["filled"] = json!(filled);
    }

    sent
}

/// All the options of the choices for the audience that leave few enough of them to an option set
/// to be shown whole, by the choice's id. Those a choice lists itself come with it.
async fn listed_options(schema: &Schema, audience: Audience) -> laravel::Result<BTreeMap<&NodeId, Vec<ChoiceOption>>> {
    let listed = OptionSet::listed(schema.option_sets(), FEW_OPTIONS).await?;

    Ok(schema
        .placed()
        .into_iter()
        .filter(|place| place.node.attributes.audience == audience)
        .filter_map(|place| {
            let set = place.node.attributes.kind.option_set()?;

            Some((&place.node.id, listed.get(&set)?.clone()))
        })
        .collect())
}

/// What a start link says besides the repository it leads to.
#[laravel::query]
pub struct StartLink {
    /// The answers it fills in the form with: see `LinkAnswers`.
    #[default]
    answers: BTreeMap<String, Value>,
}

/// Has `Redirect::intended` lead a guest to the page once they have signed in or up, as it does from
/// a page that takes it.
fn lead_back_to(request: &Request) -> laravel::Result<()> {
    request.session()?.put("url.intended", request.full_url());

    Ok(())
}

/// The path, if the user may apply to the repository that holds it.
async fn path_open_to(auth: &Auth<User>, slug: &str) -> laravel::Result<RepositoryPath> {
    let path = RepositoryPath::find_held(slug).await?;
    auth.authorize(RepositoryPolicy::apply, path.holder()?).await?;

    Ok(path)
}

/// The page a repository's start link leads to, from which a user starts an application. An
/// alternative path leads to the canonical one, and not for good: it may be released later.
pub async fn create(
    auth: Auth<User>,
    Params(slug): Params<String>,
    Query(link): Query<StartLink>,
    request: Request,
) -> laravel::Result<Response> {
    let link = LinkAnswers::from(link.answers);
    let is_guest = !auth.check().await?;
    let path = match path_open_to(&auth, &slug).await {
        // They may be one of a draft's own people. They are asked to sign in where there is nothing
        // too, so that it doesn't tell that there is a draft.
        Err(error) if is_guest && error.status() == 404 => {
            lead_back_to(&request)?;
            return Ok(redirect!(sessions::create).into_response());
        }
        path => path?,
    };
    let repository = path.holder()?;

    if path.is_alternative() {
        return Ok(redirect!(create, repository.path().await?.slug)
            .with_query(link.to_query())
            .into_response());
    }

    if is_guest && repository.accepts_applications() {
        lead_back_to(&request)?;
    }

    let is_filled_in = !link.is_empty() && !link.on(&repository.active_schema().await?).await?.is_empty();

    Ok(render_application_page(
        "Applications/Create",
        lang::get!("Apply to :name", name = repository.name),
        repository,
        props! {
            accepts_applications => repository.accepts_applications(),
            // Whether the link has answers that the form takes.
            is_filled_in,
            // Where its statistics are, which a draft has none of.
            statistics_url => (!repository.takes_tests())
                .then(|| route!(statistics::show, &path.slug))
                .transpose()?,
            repository => json!({
                "name": repository.name,
                "description": repository.description,
                "closes_at": repository.closes_at,
                "accepts_drafts_once_closed": repository.accepts_drafts_once_closed,
            }),
        },
    )
    .into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(slug): Params<String>,
    Query(link): Query<StartLink>,
) -> laravel::Result<Redirect> {
    let path = RepositoryPath::find_held(&slug).await?;
    let repository = path.holder()?;

    user.authorize(RepositoryPolicy::apply, repository).await?;

    let application = Application::start_from(&link.answers.into(), repository, &user).await?;

    Notice::ApplicationStarted.flash()?;

    Ok(redirect!(show, &application))
}
