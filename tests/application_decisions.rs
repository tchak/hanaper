use app::http::Notice;
use app::models::{
    Application as Submission, ApplicationState, ApplicationTransition, Decision, Organization, OrganizationMembership,
    Repository, Team, User, UserAgent,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support;

/// A repository with an application submitted to the team the reviewer is a member of.
async fn submitted_application() -> laravel::Result<(Repository, Submission, User)> {
    let reviewer = User::factory().create().await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() { organization_id: team.organization_id }).await?;
    repository.assign(&team).await?;

    let applicant = User::factory().create().await?;
    let mut application = Submission::start(&repository, &applicant).await?;
    support::answer_name(&application, &applicant).await?;
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;

    Ok((repository, application, reviewer))
}

fn reviewed(repository: &Repository, application: &Submission) -> String {
    format!("/repositories/{}/applications/{}", repository.id, application.id)
}

fn review(repository: &Repository, application: &Submission) -> String {
    format!("{}/review", reviewed(repository, application))
}

fn decision(repository: &Repository, application: &Submission) -> String {
    format!("{}/decision", reviewed(repository, application))
}

async fn state_of(application: &Submission) -> laravel::Result<ApplicationState> {
    Ok(application.fresh().await?.expect("the application exists").state)
}

async fn last_transition(application: &Submission) -> laravel::Result<ApplicationTransition> {
    application
        .transitions()
        .order_by(ApplicationTransition::created_at.desc())
        .first_or_fail()
        .await
}

#[laravel::test]
async fn reviewers_take_an_application_through_its_review(app: Application) -> laravel::Result<()> {
    let (repository, application, reviewer) = submitted_application().await?;
    let page = reviewed(&repository, &application);

    app.get(&page)
        .acting_as(&reviewer)
        .await
        .assert_inertia()
        .equals("can.start_review", true)
        .equals("can.cancel_review", false)
        .equals("can.decide", false)
        .equals("can.reopen_review", false)
        .has_count("history", 1)
        .equals("history.0.from_state", "draft")
        .equals("history.0.to_state", "submitted");

    app.travel(1.minute());

    app.post(review(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Repositories/Application")
        .flash("notice", Notice::ReviewStarted)
        .equals("application.state", "under_review")
        .equals("can.start_review", false)
        .equals("can.cancel_review", true)
        .equals("can.decide", true);

    app.travel(1.minute());

    app.delete(review(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::ReviewCancelled)
        .equals("application.state", "submitted");

    app.travel(1.minute());

    app.post(review(&repository, &application))
        .acting_as(&reviewer)
        .await
        .assert_redirect();

    app.travel(1.minute());

    app.post(decision(&repository, &application))
        .acting_as(&reviewer)
        .header("user-agent", "Safari")
        .from(&page)
        .json(json!({ "decision": "rejected", "reason": "  The budget is spent.  " }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::ApplicationDecided)
        .equals("application.state", "rejected")
        .equals("can.decide", false)
        .equals("can.reopen_review", true)
        .has_count("history", 5)
        .equals("history.4.from_state", "under_review")
        .equals("history.4.to_state", "rejected")
        .equals("history.4.user", reviewer.email.as_str())
        .equals("history.4.reason", "The budget is spent.");

    let rejection = last_transition(&application).await?;
    assert_eq!(rejection.user_id, Some(reviewer.id));
    assert_eq!(rejection.user_agent, "Safari");

    app.travel(1.minute());

    app.delete(decision(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .json(json!({ "reason": "Some was left over." }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::ReviewReopened)
        .equals("application.state", "under_review")
        .equals("history.5.reason", "Some was left over.");

    app.travel(1.minute());

    // An approval goes without a reason.
    app.post(decision(&repository, &application))
        .acting_as(&reviewer)
        .json(json!({ "decision": "approved", "reason": null }))
        .await
        .assert_redirect();

    assert_eq!(state_of(&application).await?, ApplicationState::Approved);
    assert_eq!(last_transition(&application).await?.reason, None);

    Ok(())
}

#[laravel::test]
async fn only_an_approval_goes_without_a_reason(app: Application) -> laravel::Result<()> {
    let (repository, mut application, reviewer) = submitted_application().await?;
    application.start_review(&reviewer, &UserAgent::new("Firefox")).await?;

    let refused: [Value; 5] = [
        json!({ "decision": "rejected" }),
        json!({ "decision": "dismissed", "reason": null }),
        json!({ "decision": "rejected", "reason": "   " }),
        json!({ "decision": "dismissed", "reason": "a".repeat(5001) }),
        json!({ "decision": "approved", "reason": "a".repeat(5001) }),
    ];

    for input in refused {
        app.post(decision(&repository, &application))
            .acting_as(&reviewer)
            .json(input)
            .await
            .assert_invalid(&["reason"]);
    }

    app.post(decision(&repository, &application))
        .acting_as(&reviewer)
        .json(json!({ "decision": "maybe", "reason": "Why not." }))
        .await
        .assert_invalid(&["decision"]);

    assert_eq!(state_of(&application).await?, ApplicationState::UnderReview);

    // Nor does taking a decision back.
    application
        .decide(Decision::Approved, None, &reviewer, &UserAgent::new("Firefox"))
        .await?;

    app.delete(decision(&repository, &application))
        .acting_as(&reviewer)
        .json(json!({ "reason": "" }))
        .await
        .assert_invalid(&["reason"]);

    assert_eq!(state_of(&application).await?, ApplicationState::Approved);

    Ok(())
}

#[laravel::test]
async fn what_another_reviewer_did_meanwhile_is_left_as_it_is(app: Application) -> laravel::Result<()> {
    let (repository, mut application, reviewer) = submitted_application().await?;
    let page = reviewed(&repository, &application);
    let browser = UserAgent::new("Firefox");

    // The page still shows it submitted: another reviewer started its review, then rejected it.
    application.start_review(&reviewer, &browser).await?;
    application
        .decide(Decision::Rejected, Some("Incomplete."), &reviewer, &browser)
        .await?;
    let transitions = application.transitions().count().await?;

    app.post(review(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::ApplicationChangedMeanwhile);

    app.delete(review(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::ApplicationChangedMeanwhile);

    app.post(decision(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .json(json!({ "decision": "approved" }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::ApplicationChangedMeanwhile);

    application.reopen_review("Too soon.", &reviewer, &browser).await?;

    app.delete(decision(&repository, &application))
        .acting_as(&reviewer)
        .from(&page)
        .json(json!({ "reason": "Too soon." }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::ApplicationChangedMeanwhile);

    assert_eq!(state_of(&application).await?, ApplicationState::UnderReview);
    assert_eq!(application.transitions().count().await?, transitions + 1);

    Ok(())
}

#[laravel::test]
async fn only_the_reviewers_move_an_application(app: Application) -> laravel::Result<()> {
    let (repository, mut application, reviewer) = submitted_application().await?;
    let organization = Organization::find_or_fail(repository.organization_id).await?;
    let manager = User::factory().create().await?;
    create!(OrganizationMembership::factory() { organization: &organization, user: &manager }).await?;
    let owner = application.ownerships().first_or_fail().await?.user_id;
    let owner = User::find_or_fail(owner).await?;

    // Neither those who manage the repository, nor those who applied.
    for user in [&manager, &owner, &User::factory().create().await?] {
        app.post(review(&repository, &application))
            .acting_as(user)
            .await
            .assert_not_found();
    }

    application.start_review(&reviewer, &UserAgent::new("Firefox")).await?;

    for user in [&manager, &owner] {
        app.delete(review(&repository, &application))
            .acting_as(user)
            .await
            .assert_not_found();

        app.post(decision(&repository, &application))
            .acting_as(user)
            .json(json!({ "decision": "approved" }))
            .await
            .assert_not_found();
    }

    // An application is moved from its own repository only.
    let (other, _, _) = submitted_application().await?;

    app.post(decision(&other, &application))
        .acting_as(&reviewer)
        .json(json!({ "decision": "approved" }))
        .await
        .assert_not_found();

    application
        .decide(Decision::Approved, None, &reviewer, &UserAgent::new("Firefox"))
        .await?;

    app.delete(decision(&repository, &application))
        .acting_as(&manager)
        .json(json!({ "reason": "Too soon." }))
        .await
        .assert_not_found();

    assert_eq!(state_of(&application).await?, ApplicationState::Approved);

    Ok(())
}

#[laravel::test]
async fn applicants_see_the_decision_and_its_reason(app: Application) -> laravel::Result<()> {
    let (repository, mut application, reviewer) = submitted_application().await?;
    let owner = application.ownerships().first_or_fail().await?.user_id;
    let owner = User::find_or_fail(owner).await?;
    let page = format!("/applications/{}", application.id);
    let browser = UserAgent::new("Firefox");

    app.get(&page)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("decision", Value::Null);

    application.start_review(&reviewer, &browser).await?;

    app.get(&page)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("decision", Value::Null);

    app.post(decision(&repository, &application))
        .acting_as(&reviewer)
        .json(json!({ "decision": "rejected", "reason": "The budget is spent." }))
        .await
        .assert_redirect();

    let rejected = application.fresh().await?.expect("the application exists");

    app.get(&page)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("decision.state", "rejected")
        .equals("decision.decided_at", json!(rejected.decided_at))
        .equals("decision.reason", "The budget is spent.");

    app.delete(decision(&repository, &application))
        .acting_as(&reviewer)
        .json(json!({ "reason": "Some was left over." }))
        .await
        .assert_redirect();

    // Taking the decision back is explained to them too.
    app.get(&page)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("decision", Value::Null)
        .has_count("history", 4)
        .equals("history.2.to_state", "rejected")
        .equals("history.2.reason", "The budget is spent.")
        .equals("history.3.from_state", "rejected")
        .equals("history.3.to_state", "under_review")
        .equals("history.3.reason", "Some was left over.");

    app.post(decision(&repository, &application))
        .acting_as(&reviewer)
        .json(json!({ "decision": "approved" }))
        .await
        .assert_redirect();

    app.get(&page)
        .acting_as(&owner)
        .await
        .assert_ok()
        // But not who the reviewers are.
        .assert_dont_see(&reviewer.email)
        .assert_inertia()
        .missing("history.4.user")
        .equals("decision.state", "approved")
        .equals("decision.reason", Value::Null);

    Ok(())
}
