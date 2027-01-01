use app::http::handlers::applications;
use app::mail::ApplicationTransitioned;
use app::models::{
    Application as Submission, ApplicationOwnership, ApplicationState, Decision, Locale, Organization, Repository,
    Team, User, UserAgent,
};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use crate::support;

/// A draft to the Research grant, owned by Abigail and Taylor, and a reviewer of the team it goes
/// to once submitted.
async fn draft() -> laravel::Result<(Submission, User, User, User)> {
    let reviewer = create!(User::factory() { email: "reviewer@example.com" }).await?;
    let team = Team::factory().with_member(&reviewer).create().await?;
    let repository = create!(Repository::factory().with_form() {
        organization_id: team.organization_id,
        name: "Research grant",
    })
    .await?;
    repository.assign(&team).await?;

    let abigail = create!(User::factory() { email: "abigail@example.com" }).await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    let application = Submission::start(&repository, &abigail).await?;
    create!(ApplicationOwnership {
        application: &application,
        user: &taylor
    })
    .await?;
    support::answer_name(&application, &abigail).await?;

    Ok((application, abigail, taylor, reviewer))
}

#[laravel::test]
async fn every_owner_hears_of_the_submission(_app: Application) -> laravel::Result<()> {
    let (mut application, abigail, taylor, _) = draft().await?;
    let organization =
        Organization::find_or_fail(application.repository().first_or_fail().await?.organization_id).await?;
    let mail = mail::fake();

    application.submit(&abigail, &UserAgent::new("Firefox")).await?;

    mail.assert_queued_times::<ApplicationTransitioned>(2);
    for owner in [&abigail, &taylor] {
        mail.assert_queued_where::<ApplicationTransitioned>(|queued| {
            let email = queued.mailable();

            queued.has_to(&owner.email)
                && queued.subject() == "Your application to Research grant was submitted"
                && email.organization == organization.name
                && email.from_state == ApplicationState::Draft
                && email.to_state == ApplicationState::Submitted
                && email.submitted_by.as_deref() == Some("abigail@example.com")
                && email.url == route!(applications::show, &application).unwrap()
                && queued
                    .html()
                    .unwrap_or_default()
                    .contains(application.short_id.as_str())
        });
    }

    Ok(())
}

#[laravel::test]
async fn each_owner_hears_of_it_in_their_own_language(_app: Application) -> laravel::Result<()> {
    let (mut application, mut abigail, _, reviewer) = draft().await?;
    update!(abigail { locale: Locale::Fr }).await?;
    let browser = UserAgent::new("Safari");
    application.submit(&abigail, &browser).await?;
    let mail = mail::fake();

    // Whoever reviews it reads in English, and so does Taylor.
    application.start_review(&reviewer, &browser).await?;

    for (owner, subject) in [
        (
            "abigail@example.com",
            "Votre dossier pour Research grant est en instruction",
        ),
        (
            "taylor@example.com",
            "Your application to Research grant is under review",
        ),
    ] {
        mail.assert_queued_where::<ApplicationTransitioned>(|queued| {
            queued.has_to(owner) && queued.subject() == subject
        });
    }

    Ok(())
}

#[laravel::test]
async fn owners_hear_of_each_step_of_the_review_and_why(_app: Application) -> laravel::Result<()> {
    let (mut application, abigail, taylor, reviewer) = draft().await?;
    let browser = UserAgent::new("Safari");
    application.submit(&abigail, &browser).await?;
    let mail = mail::fake();

    application.start_review(&reviewer, &browser).await?;
    application.cancel_review(&reviewer, &browser).await?;
    application.start_review(&reviewer, &browser).await?;
    application
        .decide(Decision::Rejected, Some("The budget is spent."), &reviewer, &browser)
        .await?;
    application
        .reopen_review("Some was left over.", &reviewer, &browser)
        .await?;
    application
        .decide(Decision::Approved, None, &reviewer, &browser)
        .await?;

    let subjects: Vec<_> = mail
        .queued::<ApplicationTransitioned>()
        .iter()
        .filter(|queued| queued.has_to(&taylor.email))
        .map(|queued| (queued.subject().to_string(), queued.mailable().reason.clone()))
        .collect();
    assert_eq!(
        subjects,
        [
            ("Your application to Research grant is under review".into(), None),
            (
                "The review of your application to Research grant was cancelled".into(),
                None
            ),
            ("Your application to Research grant is under review".into(), None),
            (
                "Your application to Research grant was rejected".into(),
                Some("The budget is spent.".into())
            ),
            (
                "Your application to Research grant is under review again".into(),
                Some("Some was left over.".into())
            ),
            ("Your application to Research grant was approved".into(), None),
        ]
    );
    mail.assert_queued_times::<ApplicationTransitioned>(12);

    mail.assert_queued_where::<ApplicationTransitioned>(|queued| {
        queued.has_to(&abigail.email) && queued.html().is_some_and(|html| html.contains("The budget is spent."))
    });
    for queued in mail.queued::<ApplicationTransitioned>() {
        let html = queued.html().expect("the email has a body");
        assert!(!html.contains(&reviewer.email), "the reviewer stays anonymous");
    }

    Ok(())
}
