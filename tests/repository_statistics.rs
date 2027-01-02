use app::http::handlers::applications;
use app::models::{
    Application as Submission, ApplicationState, Decision, Decisions, Repository, RepositoryState,
    RepositoryStatistics, User, UserAgent,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;

fn paris() -> Application {
    app::testing::configure()
        .with_env("APP_TIMEZONE", "Europe/Paris")
        .create()
}

fn at(time: &str) -> Timestamp {
    time.parse().expect("a moment")
}

fn day(date: &str) -> Date {
    date.parse().expect("a day")
}

fn firefox() -> UserAgent {
    UserAgent::new("Firefox")
}

/// An application as it was submitted at the time.
async fn submitted(app: &Application, repository: &Repository, user: &User, time: &str) -> laravel::Result<Submission> {
    app.travel_to(at(time));
    let mut application = Submission::start(repository, user).await?;
    application.submit(user, &firefox()).await?;

    Ok(application)
}

async fn decide(application: &mut Submission, decision: Decision, user: &User) -> laravel::Result<()> {
    if application.state == ApplicationState::Submitted {
        application.start_review(user, &firefox()).await?;
    }

    application
        .decide(decision, Some("As decided."), user, &firefox())
        .await
}

/// What the page tells of the decisions on the day.
async fn told_on(app: &Application, repository: &Repository, date: &str) -> laravel::Result<Option<Decisions>> {
    app.travel_to(at(&format!("{date}T12:00:00Z")));

    Ok(RepositoryStatistics::of(repository).await?.decisions)
}

/// Applications submitted at noon that day, each decided on after so many hours.
async fn decided(
    app: &Application,
    repository: &Repository,
    user: &User,
    date: &str,
    decisions: &[(usize, i64, Decision)],
) -> laravel::Result<()> {
    for (count, hours, decision) in decisions {
        for _ in 0..*count {
            let mut application = submitted(app, repository, user, &format!("{date}T12:00:00Z")).await?;
            app.travel(hours.hours());
            decide(&mut application, *decision, user).await?;
        }
    }

    Ok(())
}

#[laravel::test]
async fn anyone_sees_what_to_expect_of_a_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = create!(Repository::factory().published() { name: "Grants" }).await?;
    decided(
        &app,
        &repository,
        &user,
        "2026-03-01",
        &[
            (10, 36, Decision::Approved),
            (7, 10 * 24, Decision::Approved),
            (1, 10 * 24, Decision::Dismissed),
            (2, 40 * 24, Decision::Rejected),
        ],
    )
    .await?;
    submitted(&app, &repository, &user, "2026-05-02T12:00:00Z").await?;
    let mut under_review = submitted(&app, &repository, &user, "2026-05-02T12:00:00Z").await?;
    under_review.start_review(&user, &firefox()).await?;
    Submission::start(&repository, &user).await?;
    // Another repository has statistics of its own.
    let other = Repository::factory().published().create().await?;
    decided(&app, &other, &user, "2026-03-01", &[(1, 24, Decision::Rejected)]).await?;
    submitted(&app, &other, &user, "2026-05-02T12:00:00Z").await?;
    app.travel_to(at("2026-06-15T12:00:00Z"));
    let of_other = RepositoryStatistics::of(&other).await?;

    assert_eq!((of_other.waiting, of_other.months[0].submitted), (1, 1));
    assert!(of_other.decisions.is_none());

    let path = repository.path().await?.slug;

    app.get(format!("/start/{path}"))
        .await
        .assert_inertia()
        .equals("statistics_url", route!(applications::statistics::show, &path)?);
    let page = app.get(format!("/start/{path}/statistics")).await;
    page.assert_ok()
        .assert_inertia()
        .component("Applications/Statistics")
        .equals("title", "Statistics of Grants")
        .equals("statistics.waiting", 2)
        .equals("statistics.decisions.first_month", "2026-03-01")
        .equals("statistics.decisions.last_month", "2026-04-01")
        // 36 hours are within 2 days, not 1.
        .equals("statistics.decisions.half_within", 2)
        .equals("statistics.decisions.most_within", 10)
        .equals("statistics.decisions.approved", 85)
        .equals("statistics.decisions.rejected", 10)
        .equals("statistics.decisions.dismissed", 5)
        // From the first month that had something in it.
        .has_count("statistics.months", 3)
        .equals("statistics.months.0.month", "2026-03-01")
        .equals("statistics.months.0.submitted", 20)
        .equals("statistics.months.0.decided", 18)
        .equals("statistics.months.1.submitted", 0)
        .equals("statistics.months.1.decided", 2)
        .equals("statistics.months.2.submitted", 2)
        .equals("statistics.months.2.decided", 0);

    let statistics = RepositoryStatistics::of(&repository).await?;
    let times = statistics.decisions.expect("there are enough decisions").times;
    let shares: Vec<u8> = times.iter().map(|time| time.share).collect();

    assert_eq!(shares, [0, 50, 0, 40, 0, 10, 0, 0]);

    Ok(())
}

#[laravel::test]
async fn too_few_decisions_are_not_told_of(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    decided(&app, &repository, &user, "2026-03-01", &[(19, 24, Decision::Approved)]).await?;
    // This one is decided on in a month that isn't over, where it would tell how it ended.
    let mut last = submitted(&app, &repository, &user, "2026-04-30T12:00:00Z").await?;
    app.travel_to(at("2026-05-04T12:00:00Z"));
    decide(&mut last, Decision::Rejected, &user).await?;

    let before = RepositoryStatistics::of(&repository).await?;
    app.travel_to(at("2026-06-01T12:00:00Z"));
    let after = RepositoryStatistics::of(&repository).await?;

    assert!(before.decisions.is_none());
    assert_eq!((before.months[0].submitted, before.months[0].decided), (19, None));
    assert!(after.decisions.is_some());
    assert_eq!(after.months[0].decided, Some(19));
    assert_eq!(after.months[2].decided, Some(1));

    Ok(())
}

#[laravel::test]
async fn decisions_wait_until_there_are_enough_to_be_told_together(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    decided(
        &app,
        &repository,
        &user,
        "2026-03-01",
        &[(14, 24, Decision::Approved), (5, 24, Decision::Rejected)],
    )
    .await?;
    let mut reopened = submitted(&app, &repository, &user, "2026-03-01T12:00:00Z").await?;
    decide(&mut reopened, Decision::Rejected, &user).await?;
    let first = told_on(&app, &repository, "2026-04-01").await?.expect("there are 20");

    // Neither what is decided next nor what is taken back changes what was told.
    decided(&app, &repository, &user, "2026-04-02", &[(18, 24, Decision::Approved)]).await?;
    reopened.reopen_review("A mistake.", &user, &firefox()).await?;
    decide(&mut reopened, Decision::Approved, &user).await?;
    let second = told_on(&app, &repository, "2026-05-01").await?;

    assert_eq!((first.approved, first.rejected), (70, Some(30)));
    assert_eq!(serde_json::to_value(&second)?, serde_json::to_value(&first)?);

    decided(&app, &repository, &user, "2026-05-02", &[(1, 24, Decision::Approved)]).await?;
    let third = told_on(&app, &repository, "2026-06-01").await?.expect("there are 40");

    // 34 of 40, the one taken back counting for each of its decisions.
    assert_eq!((third.approved, third.rejected), (85, Some(15)));
    assert_eq!(third.last_month, day("2026-05-01"));

    Ok(())
}

#[laravel::test]
async fn that_all_ended_the_same_way_is_not_told(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let approving = Repository::factory().published().create().await?;
    decided(&app, &approving, &user, "2026-03-01", &[(20, 24, Decision::Approved)]).await?;
    let refusing = Repository::factory().published().create().await?;
    decided(
        &app,
        &refusing,
        &user,
        "2026-03-01",
        &[(10, 24, Decision::Rejected), (10, 24, Decision::Dismissed)],
    )
    .await?;

    let approving = told_on(&app, &approving, "2026-04-01").await?.expect("there are 20");
    let refusing = told_on(&app, &refusing, "2026-04-01").await?.expect("there are 20");

    // As when one of the 20 had ended otherwise.
    assert_eq!(
        (approving.approved, approving.rejected, approving.dismissed),
        (95, Some(5), Some(5))
    );
    // The two halves would add up to all of them.
    assert_eq!(
        (refusing.approved, refusing.rejected, refusing.dismissed),
        (5, None, None)
    );

    Ok(())
}

#[laravel::test]
async fn what_was_decided_over_a_year_before_is_left_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    decided(&app, &repository, &user, "2025-03-01", &[(20, 24, Decision::Rejected)]).await?;
    decided(&app, &repository, &user, "2026-03-01", &[(20, 24, Decision::Approved)]).await?;
    app.travel_to(at("2026-04-01T12:00:00Z"));

    let statistics = RepositoryStatistics::of(&repository).await?;
    let decisions = statistics.decisions.expect("there are enough decisions");

    assert_eq!(decisions.first_month, day("2026-03-01"));
    assert_eq!(decisions.approved, 95);
    assert_eq!(statistics.months.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_reopened_application_counts_from_its_submission_to_its_last_decision(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    decided(&app, &repository, &user, "2026-03-01", &[(19, 24, Decision::Approved)]).await?;
    let mut reopened = submitted(&app, &repository, &user, "2026-03-01T12:00:00Z").await?;
    app.travel(1.day());
    decide(&mut reopened, Decision::Rejected, &user).await?;
    app.travel(1.day());
    reopened.reopen_review("A mistake.", &user, &firefox()).await?;
    app.travel(18.days());
    decide(&mut reopened, Decision::Approved, &user).await?;
    app.travel_to(at("2026-04-01T12:00:00Z"));

    let statistics = RepositoryStatistics::of(&repository).await?;
    let decisions = statistics.decisions.expect("there are enough decisions");
    let times: Vec<(i32, u8)> = decisions.times.iter().map(|time| (time.from, time.share)).collect();

    assert_eq!(decisions.approved, 95);
    assert_eq!(times[0], (1, 95));
    assert_eq!(times[4], (15, 5));

    Ok(())
}

#[laravel::test(app = paris)]
async fn months_are_those_of_the_time_zone(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    // In Paris, it is already the 1st of April.
    submitted(&app, &repository, &user, "2026-03-31T22:30:00Z").await?;
    app.travel_to(at("2026-04-30T21:30:00Z"));
    let before = RepositoryStatistics::of(&repository).await?;
    app.travel_to(at("2026-04-30T22:30:00Z"));
    let after = RepositoryStatistics::of(&repository).await?;

    assert!(before.months.is_empty());
    assert_eq!(after.months[0].month, day("2026-04-01"));
    assert_eq!(after.months[0].submitted, 1);

    Ok(())
}

#[laravel::test]
async fn a_draft_has_no_statistics(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut repository = Repository::factory().create().await?;
    let path = repository.path().await?.slug;

    app.get(format!("/start/{path}/statistics")).await.assert_not_found();
    app.get(format!("/start/{path}/statistics"))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.get("/start/nowhere/statistics").await.assert_not_found();

    update!(repository {
        state: RepositoryState::Published,
        published_at: laravel::now(),
    })
    .await?;
    app.get(format!("/start/{path}/statistics")).await.assert_ok();
    update!(repository {
        state: RepositoryState::Closed,
        closed_at: laravel::now(),
    })
    .await?;
    app.get(format!("/start/{path}/statistics")).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_alternative_path_leads_to_the_statistics_of_the_main_one(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().published().create().await?;
    repository.add_path("old-grants").await?;
    let path = repository.path().await?.slug;

    app.get("/start/old-grants/statistics")
        .await
        .assert_redirect_to(format!("/start/{path}/statistics"));

    Ok(())
}
