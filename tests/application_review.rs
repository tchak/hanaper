use app::models::{
    Application as Submission, ApplicationState, ApplicationTransition, Decision, Repository, User, UserAgent,
};
use laravel::testing::prelude::*;

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

/// An application submitted to a published repository, and a user to review it.
async fn submitted_application() -> laravel::Result<(Submission, User)> {
    let applicant = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;

    application.submit(&applicant, &browser()).await?;

    Ok((application, User::factory().create().await?))
}

async fn fresh(application: &Submission) -> laravel::Result<Submission> {
    Ok(application.fresh().await?.expect("the application exists"))
}

#[laravel::test]
async fn a_submitted_application_is_put_under_review(app: Application) -> laravel::Result<()> {
    let (mut application, reviewer) = submitted_application().await?;

    assert_eq!(application.review_started_at, None);
    assert_eq!(application.review_started_by_id, None);

    app.travel(1.day()).freeze_second();

    application.start_review(&reviewer, &UserAgent::new("Safari")).await?;

    let reviewed = fresh(&application).await?;

    assert_eq!(reviewed.state, ApplicationState::UnderReview);
    assert!(reviewed.review_started_at > reviewed.submitted_at);
    assert_eq!(reviewed.review_started_by_id, Some(reviewer.id));
    assert_eq!(reviewed.decided_at, None);
    assert_eq!(reviewed.decided_by_id, None);
    // The application given to the review is brought up to date.
    assert_eq!(application.state, reviewed.state);
    assert_eq!(application.review_started_at, reviewed.review_started_at);

    let transitions = application
        .transitions()
        .order_by(ApplicationTransition::created_at)
        .get()
        .await?;

    assert_eq!(transitions.len(), 2);
    assert_eq!(transitions[1].from_state, ApplicationState::Submitted);
    assert_eq!(transitions[1].to_state, ApplicationState::UnderReview);
    assert_eq!(transitions[1].user_id, Some(reviewer.id));
    assert_eq!(transitions[1].repository_revision_id, reviewed.repository_revision_id);
    assert_eq!(transitions[1].user_agent, "Safari");
    assert_eq!(Some(transitions[1].created_at), reviewed.review_started_at);

    Ok(())
}

#[laravel::test]
async fn a_review_ends_with_a_decision(app: Application) -> laravel::Result<()> {
    let decisions = [
        (Decision::Approved, ApplicationState::Approved),
        (Decision::Rejected, ApplicationState::Rejected),
        (Decision::Dismissed, ApplicationState::Dismissed),
    ];

    for (decision, state) in decisions {
        let (mut application, reviewer) = submitted_application().await?;
        let another = User::factory().create().await?;

        application.start_review(&reviewer, &browser()).await?;
        app.travel(1.day()).freeze_second();
        application
            .decide(
                decision,
                Some("The budget is spent."),
                &another,
                &UserAgent::new("Safari"),
            )
            .await?;

        let decided = fresh(&application).await?;

        assert_eq!(decided.state, state);
        assert!(decided.decided_at > decided.review_started_at);
        assert_eq!(decided.decided_by_id, Some(another.id));
        // Who started the review, and when, stays.
        assert_eq!(decided.review_started_by_id, Some(reviewer.id));
        assert_eq!(application.decided_at, decided.decided_at);

        let transitions = application
            .transitions()
            .order_by(ApplicationTransition::created_at)
            .get()
            .await?;

        assert_eq!(transitions.len(), 3);
        assert_eq!(transitions[2].from_state, ApplicationState::UnderReview);
        assert_eq!(transitions[2].to_state, state);
        assert_eq!(transitions[2].user_id, Some(another.id));
        assert_eq!(transitions[2].repository_revision_id, decided.repository_revision_id);
        assert_eq!(transitions[2].user_agent, "Safari");
        assert_eq!(transitions[2].reason.as_deref(), Some("The budget is spent."));
        assert_eq!(Some(transitions[2].created_at), decided.decided_at);
    }

    Ok(())
}

#[laravel::test]
async fn a_review_follows_the_states_in_order(_app: Application) -> laravel::Result<()> {
    let applicant = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let mut draft = Submission::start(&repository, &applicant).await?;
    let (mut application, reviewer) = submitted_application().await?;

    // A draft is not reviewed, and a decision is not made before the review has started.
    assert!(draft.start_review(&reviewer, &browser()).await.is_err());
    assert!(
        draft
            .decide(Decision::Approved, None, &reviewer, &browser())
            .await
            .is_err()
    );
    assert!(
        application
            .decide(Decision::Approved, None, &reviewer, &browser())
            .await
            .is_err()
    );

    assert_eq!(fresh(&draft).await?.state, ApplicationState::Draft);
    assert_eq!(draft.transitions().count().await?, 0);
    assert_eq!(fresh(&application).await?.state, ApplicationState::Submitted);
    assert_eq!(application.transitions().count().await?, 1);

    // A review starts once, and ends once.
    application.start_review(&reviewer, &browser()).await?;
    let started = fresh(&application).await?;

    assert!(application.start_review(&applicant, &browser()).await.is_err());
    assert_eq!(fresh(&application).await?.review_started_by_id, Some(reviewer.id));
    assert_eq!(fresh(&application).await?.review_started_at, started.review_started_at);

    application
        .decide(Decision::Rejected, Some("Incomplete."), &reviewer, &browser())
        .await?;

    assert!(
        application
            .decide(Decision::Approved, None, &reviewer, &browser())
            .await
            .is_err()
    );
    assert!(application.start_review(&reviewer, &browser()).await.is_err());
    assert_eq!(fresh(&application).await?.state, ApplicationState::Rejected);
    assert_eq!(application.transitions().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn a_review_is_cancelled(app: Application) -> laravel::Result<()> {
    let (mut application, reviewer) = submitted_application().await?;
    let another = User::factory().create().await?;
    let submitted = fresh(&application).await?;

    application.start_review(&reviewer, &browser()).await?;
    app.travel(1.day());
    application.cancel_review(&another, &UserAgent::new("Safari")).await?;

    let cancelled = fresh(&application).await?;

    assert_eq!(cancelled.state, ApplicationState::Submitted);
    assert_eq!(cancelled.review_started_at, None);
    assert_eq!(cancelled.review_started_by_id, None);
    // It stays submitted when, and by whom, it was.
    assert_eq!(cancelled.submitted_at, submitted.submitted_at);
    assert_eq!(cancelled.submitted_by_id, submitted.submitted_by_id);
    assert_eq!(application.state, cancelled.state);
    assert_eq!(application.review_started_at, None);

    let transition = application
        .transitions()
        .order_by(ApplicationTransition::created_at.desc())
        .first_or_fail()
        .await?;

    assert_eq!(transition.from_state, ApplicationState::UnderReview);
    assert_eq!(transition.to_state, ApplicationState::Submitted);
    assert_eq!(transition.user_id, Some(another.id));
    assert_eq!(transition.user_agent, "Safari");

    // Another review can start.
    application.start_review(&another, &browser()).await?;
    assert_eq!(fresh(&application).await?.review_started_by_id, Some(another.id));
    assert_eq!(application.transitions().count().await?, 4);

    Ok(())
}

#[laravel::test]
async fn a_decision_is_taken_back(app: Application) -> laravel::Result<()> {
    for decision in [Decision::Approved, Decision::Rejected, Decision::Dismissed] {
        let (mut application, reviewer) = submitted_application().await?;
        let another = User::factory().create().await?;

        application.start_review(&reviewer, &browser()).await?;
        let started = fresh(&application).await?;
        app.travel(1.day());
        application
            .decide(decision, Some("Too late."), &reviewer, &browser())
            .await?;
        app.travel(1.day());
        application
            .reopen_review("It arrived on time.", &another, &UserAgent::new("Safari"))
            .await?;

        let reopened = fresh(&application).await?;

        assert_eq!(reopened.state, ApplicationState::UnderReview);
        assert_eq!(reopened.decided_at, None);
        assert_eq!(reopened.decided_by_id, None);
        // The review is still the one that was started.
        assert_eq!(reopened.review_started_at, started.review_started_at);
        assert_eq!(reopened.review_started_by_id, Some(reviewer.id));
        assert_eq!(application.state, reopened.state);
        assert_eq!(application.decided_at, None);

        let transition = application
            .transitions()
            .order_by(ApplicationTransition::created_at.desc())
            .first_or_fail()
            .await?;

        assert_eq!(transition.from_state, decision.state());
        assert_eq!(transition.to_state, ApplicationState::UnderReview);
        assert_eq!(transition.user_id, Some(another.id));
        assert_eq!(transition.user_agent, "Safari");
        assert_eq!(transition.reason.as_deref(), Some("It arrived on time."));

        // Another decision can be made.
        application
            .decide(Decision::Approved, None, &another, &browser())
            .await?;
        assert_eq!(fresh(&application).await?.decided_by_id, Some(another.id));
    }

    Ok(())
}

#[laravel::test]
async fn only_the_last_step_of_a_review_is_taken_back(_app: Application) -> laravel::Result<()> {
    let (mut application, reviewer) = submitted_application().await?;

    assert!(application.cancel_review(&reviewer, &browser()).await.is_err());
    assert!(
        application
            .reopen_review("Too soon.", &reviewer, &browser())
            .await
            .is_err()
    );
    assert_eq!(fresh(&application).await?.state, ApplicationState::Submitted);

    application.start_review(&reviewer, &browser()).await?;

    assert!(
        application
            .reopen_review("Too soon.", &reviewer, &browser())
            .await
            .is_err()
    );
    assert_eq!(fresh(&application).await?.state, ApplicationState::UnderReview);

    application
        .decide(Decision::Approved, None, &reviewer, &browser())
        .await?;

    assert!(application.cancel_review(&reviewer, &browser()).await.is_err());
    assert_eq!(fresh(&application).await?.state, ApplicationState::Approved);
    assert_eq!(application.transitions().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn only_an_approval_goes_without_a_reason(_app: Application) -> laravel::Result<()> {
    for decision in [Decision::Rejected, Decision::Dismissed] {
        let (mut application, reviewer) = submitted_application().await?;
        application.start_review(&reviewer, &browser()).await?;

        assert!(application.decide(decision, None, &reviewer, &browser()).await.is_err());
        assert_eq!(fresh(&application).await?.state, ApplicationState::UnderReview);
    }

    let (mut application, reviewer) = submitted_application().await?;
    application.start_review(&reviewer, &browser()).await?;
    application
        .decide(Decision::Approved, None, &reviewer, &browser())
        .await?;

    let transition = application
        .transitions()
        .order_by(ApplicationTransition::created_at.desc())
        .first_or_fail()
        .await?;

    assert_eq!(transition.to_state, ApplicationState::Approved);
    assert_eq!(transition.reason, None);

    Ok(())
}
