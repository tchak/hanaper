use app::http::Notice;
use app::mail::ApplicationTransitioned;
use app::models::schema::{Audience, NodeAttributes, NodeKind};
use app::models::{
    Application as Submission, ApplicationDocument, ApplicationState, ApplicationTransition, Decision, HistoryEvent,
    OnSubmission, Organization, Reader, Repository, User, UserAgent,
};
use laravel::db;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

fn path(repository: &Repository) -> String {
    format!("/repositories/{}/submission", repository.id)
}

async fn fresh(application: &Submission) -> laravel::Result<Submission> {
    Ok(application.fresh().await?.expect("the application exists"))
}

/// A repository whose applications go on by themselves so, with a draft that can be submitted.
async fn draft_to(on_submission: OnSubmission) -> laravel::Result<(Repository, Submission, User)> {
    let repository = create!(Repository::factory().with_form().published() { on_submission }).await?;
    let applicant = User::factory().create().await?;
    let application = Submission::start(&repository, &applicant).await?;
    support::answer_name(&application, &applicant).await?;

    Ok((repository, application, applicant))
}

/// Each transition of the application, in the order of its history, with whether it was automatic.
async fn log(application: &Submission) -> laravel::Result<Vec<(ApplicationState, bool)>> {
    Ok(application
        .history(Reader::Reviewer)
        .await?
        .into_iter()
        .filter_map(|entry| match entry.event {
            HistoryEvent::StateChange {
                to_state, automatic, ..
            } => Some((to_state, automatic)),
            _ => None,
        })
        .collect())
}

#[laravel::test]
async fn managers_choose_what_becomes_of_submitted_applications(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;

    app.get(format!("{}/edit", path(&repository)))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Submission")
        .equals("repository.on_submission", "wait")
        .equals("repository.requires_review", false);

    app.patch(path(&repository))
        .acting_as(&manager)
        .json(json!({ "on_submission": "approve" }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Show")
        .flash("notice", Notice::SubmissionUpdated);

    let changed = repository.fresh().await?.expect("the repository exists");
    assert_eq!(changed.on_submission, OnSubmission::Approve);

    // The editor of the form warns of the fields that would hold an approval back.
    app.get(format!("/repositories/{}/schema", repository.id))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.on_submission", "approve");

    Ok(())
}

#[laravel::test]
async fn only_managers_choose_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;

    app.get(format!("{}/edit", path(&repository)))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.patch(path(&repository))
        .acting_as(&user)
        .json(json!({ "on_submission": "approve" }))
        .await
        .assert_not_found();

    let unchanged = repository.fresh().await?.expect("the repository exists");
    assert_eq!(unchanged.on_submission, OnSubmission::Wait);

    Ok(())
}

#[laravel::test]
async fn an_application_is_put_under_review_as_it_is_submitted(app: Application) -> laravel::Result<()> {
    let (_, application, applicant) = draft_to(OnSubmission::StartReview).await?;

    app.get(format!("/applications/{}", application.id))
        .acting_as(&applicant)
        .await
        .assert_inertia()
        .equals("repository.allows_corrections", false);

    app.post(format!("/applications/{}/submission", application.id))
        .acting_as(&applicant)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Applications/Submission")
        .equals("application.state", "under_review");

    let submitted = fresh(&application).await?;
    assert_eq!(submitted.state, ApplicationState::UnderReview);
    assert_eq!(submitted.submitted_by_id, Some(applicant.id));
    assert_eq!(submitted.review_started_at, submitted.submitted_at);
    assert_eq!(submitted.review_started_by_id, None);

    app.get(format!("/applications/{}", application.id))
        .acting_as(&applicant)
        .await
        .assert_inertia()
        .equals("can.correct", false)
        .has_count("history", 2)
        .equals("history.0.to_state", "submitted")
        .equals("history.0.automatic", false)
        .equals("history.1.to_state", "under_review")
        .equals("history.1.automatic", true);

    Ok(())
}

#[laravel::test]
async fn an_application_is_approved_as_it_is_submitted(_app: Application) -> laravel::Result<()> {
    let (repository, mut application, applicant) = draft_to(OnSubmission::Approve).await?;

    application.submit(&applicant, &browser()).await?;

    let approved = fresh(&application).await?;
    assert_eq!(approved.state, ApplicationState::Approved);
    assert_eq!(application.state, ApplicationState::Approved);
    assert_eq!(approved.decided_at, approved.submitted_at);
    assert_eq!(approved.decided_by_id, None);
    assert_eq!(
        approved.team_id,
        repository
            .fresh()
            .await?
            .and_then(|repository| repository.default_team_id)
    );
    // Whatever their ids, which are random within a millisecond.
    db::query!(
        "UPDATE application_transitions SET id = 'ffffffff-ffff-7fff-bfff-ffffffffffff' \
         WHERE application_id = {application.id} AND to_state = 'submitted'"
    )
    .update()
    .await?;
    assert_eq!(
        log(&application).await?,
        [
            (ApplicationState::Submitted, false),
            (ApplicationState::UnderReview, true),
            (ApplicationState::Approved, true),
        ]
    );
    let approval = application
        .transitions()
        .filter(ApplicationTransition::to_state.eq(ApplicationState::Approved))
        .first_or_fail()
        .await?;
    assert_eq!(approval.user_agent, "redpoll (submission)");

    // The three were made at once, and are told in their order.
    let document = ApplicationDocument::of(&application, Reader::Applicant).await?;
    let data = serde_json::to_value(&document)?;
    let told: Vec<_> = data["history"]
        .as_array()
        .expect("a history")
        .iter()
        .map(|entry| (entry["to_state"].clone(), entry["automatic"].clone()))
        .collect();
    assert_eq!(
        told,
        [
            (json!("submitted"), json!(false)),
            (json!("under_review"), json!(true)),
            (json!("approved"), json!(true)),
        ]
    );
    assert!(document.render().await?.starts_with(b"%PDF-"));

    Ok(())
}

#[laravel::test]
async fn an_application_goes_on_by_itself_only_once(app: Application) -> laravel::Result<()> {
    let (_, mut application, applicant) = draft_to(OnSubmission::Approve).await?;
    let reviewer = User::factory().create().await?;
    application.submit(&applicant, &browser()).await?;

    app.travel(1.minute());
    application.reopen_review("A mistake.", &reviewer, &browser()).await?;
    assert_eq!(fresh(&application).await?.state, ApplicationState::UnderReview);

    app.travel(1.minute());
    application.cancel_review(&reviewer, &browser()).await?;
    assert_eq!(fresh(&application).await?.state, ApplicationState::Submitted);
    assert!(fresh(&application).await?.can_be_corrected());

    // It can't be submitted again, and its reviewers take it from there.
    assert!(application.submit(&applicant, &browser()).await.is_err());

    app.travel(1.minute());
    application.start_review(&reviewer, &browser()).await?;
    assert_eq!(fresh(&application).await?.state, ApplicationState::UnderReview);

    let automatic = log(&application)
        .await?
        .iter()
        .filter(|(_, automatic)| *automatic)
        .count();
    assert_eq!(automatic, 2);

    Ok(())
}

#[laravel::test]
async fn the_choice_only_counts_for_what_is_submitted_from_then_on(_app: Application) -> laravel::Result<()> {
    let (repository, mut submitted, applicant) = draft_to(OnSubmission::Wait).await?;
    let mut draft = Submission::start(&repository, &applicant).await?;
    support::answer_name(&draft, &applicant).await?;
    submitted.submit(&applicant, &browser()).await?;

    repository.set_on_submission(OnSubmission::Approve).await?;

    assert_eq!(fresh(&submitted).await?.state, ApplicationState::Submitted);

    // A draft started before goes by what is set as it is submitted.
    draft.submit(&applicant, &browser()).await?;
    assert_eq!(fresh(&draft).await?.state, ApplicationState::Approved);
    assert_eq!(fresh(&submitted).await?.state, ApplicationState::Submitted);

    Ok(())
}

#[laravel::test]
async fn an_application_its_reviewers_have_to_answer_for_stays_under_review(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let mut repository =
        create!(Repository::factory().with_reviewers().with_form() { organization: &organization }).await?;
    repository
        .edit_schema(|schema| {
            let name = support::labelled(schema, "Name");
            let verdict = NodeAttributes {
                label: "Verdict".to_owned(),
                description: None,
                audience: Audience::Reviewers,
                read_only: false,
                condition: None,
                kind: NodeKind::Text {
                    required: true,
                    max_length: None,
                },
            };

            schema.add_node(verdict, support::after(&name))
        })
        .await?;
    repository.publish(&manager, &browser()).await?;
    update!(repository {
        on_submission: OnSubmission::Approve
    })
    .await?;

    app.get(format!("{}/edit", path(&repository)))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("repository.requires_review", true);

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    support::answer_name(&application, &applicant).await?;
    application.submit(&applicant, &browser()).await?;

    let submitted = fresh(&application).await?;
    assert_eq!(submitted.state, ApplicationState::UnderReview);
    assert_eq!(submitted.decided_at, None);
    assert_eq!(
        log(&application).await?,
        [
            (ApplicationState::Submitted, false),
            (ApplicationState::UnderReview, true)
        ]
    );

    Ok(())
}

#[laravel::test]
async fn owners_hear_of_the_submission_and_of_the_approval_only(_app: Application) -> laravel::Result<()> {
    let (_, mut application, applicant) = draft_to(OnSubmission::Approve).await?;
    let mail = mail::fake();

    application.submit(&applicant, &browser()).await?;

    let queued = mail.queued::<ApplicationTransitioned>();
    let sent: Vec<_> = queued
        .iter()
        .map(|queued| (queued.mailable().to_state, queued.html().expect("the email has a body")))
        .collect();
    let [
        (ApplicationState::Submitted, submission),
        (ApplicationState::Approved, approval),
    ] = sent.as_slice()
    else {
        panic!("one email about the submission, then one about the approval");
    };

    assert!(submission.contains("It can no longer be corrected."));
    assert!(!submission.contains("its owners can still correct it"));
    assert!(!approval.contains("The reviewers of"));

    Ok(())
}

#[laravel::test]
async fn owners_hear_of_the_reviewers_when_they_approve_it_again(_app: Application) -> laravel::Result<()> {
    let (_, mut application, applicant) = draft_to(OnSubmission::Approve).await?;
    let reviewer = User::factory().create().await?;
    application.submit(&applicant, &browser()).await?;
    application.reopen_review("A mistake.", &reviewer, &browser()).await?;
    let mail = mail::fake();

    application
        .decide(Decision::Approved, None, &reviewer, &browser())
        .await?;

    mail.assert_queued_where::<ApplicationTransitioned>(|queued| {
        queued.html().is_some_and(|html| html.contains("The reviewers of"))
    });

    Ok(())
}

#[laravel::test]
async fn a_review_nobody_started_is_cancelled_as_it_is_by_then(_app: Application) -> laravel::Result<()> {
    let (_, mut application, applicant) = draft_to(OnSubmission::StartReview).await?;
    let (reviewer, another) = (User::factory().create().await?, User::factory().create().await?);
    application.submit(&applicant, &browser()).await?;

    // Read before somebody else cancels the review, and starts one of their own.
    let mut read = fresh(&application).await?;
    application.cancel_review(&another, &browser()).await?;
    application.start_review(&another, &browser()).await?;

    read.cancel_review(&reviewer, &browser()).await?;

    let cancelled = fresh(&application).await?;
    assert_eq!(cancelled.state, ApplicationState::Submitted);
    assert_eq!(cancelled.review_started_at, None);
    assert_eq!(cancelled.review_started_by_id, None);
    assert_eq!(read.review_started_by_id, None);

    Ok(())
}

#[laravel::test]
async fn a_decision_nobody_made_is_taken_back_as_it_is_by_then(_app: Application) -> laravel::Result<()> {
    let (_, mut application, applicant) = draft_to(OnSubmission::Approve).await?;
    let (reviewer, another) = (User::factory().create().await?, User::factory().create().await?);
    application.submit(&applicant, &browser()).await?;

    // Read before somebody else takes the approval back, and makes a decision of their own.
    let mut read = fresh(&application).await?;
    application.reopen_review("Too soon.", &another, &browser()).await?;
    application
        .decide(Decision::Rejected, Some("Too late."), &another, &browser())
        .await?;

    read.reopen_review("It arrived on time.", &reviewer, &browser()).await?;

    let reopened = fresh(&application).await?;
    assert_eq!(reopened.state, ApplicationState::UnderReview);
    assert_eq!(reopened.decided_at, None);
    assert_eq!(reopened.decided_by_id, None);
    assert_eq!(read.decided_by_id, None);

    Ok(())
}
