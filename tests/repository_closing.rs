use app::http::Notice;
use app::models::{
    Application as Submission, ApplicationState, Organization, Repository, RepositoryState, RepositoryTransition, User,
    UserAgent,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

async fn organization_and_manager() -> laravel::Result<(Organization, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((organization, manager))
}

async fn fresh(repository: &Repository) -> laravel::Result<Repository> {
    Ok(repository.fresh().await?.expect("the repository exists"))
}

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

fn closing(repository: &Repository) -> String {
    format!("/repositories/{}/closing", repository.id)
}

fn submission(application: &Submission) -> String {
    format!("/applications/{}/submission", application.id)
}

#[laravel::test]
async fn managers_choose_whether_drafts_are_accepted_once_closed(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;
    let closed = create!(Repository::factory().closed() { organization: &organization }).await?;

    for repository in [&published, &closed] {
        app.get(format!("{}/edit", closing(repository)))
            .acting_as(&manager)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Repositories/Closing")
            .equals("repository.accepts_drafts_once_closed", false);

        app.patch(closing(repository))
            .acting_as(&manager)
            .json(json!({ "closes_automatically": false, "accepts_drafts_once_closed": true }))
            .follow_redirects()
            .await
            .assert_ok()
            .assert_inertia()
            .component("Repositories/Show")
            .equals("repository.accepts_drafts_once_closed", true)
            .flash("notice", Notice::ClosingUpdated);

        let changed = fresh(repository).await?;

        assert!(changed.accepts_drafts_once_closed);
        assert_eq!(changed.state, repository.state);
    }

    Ok(())
}

#[laravel::test]
async fn only_managers_change_how_a_repository_closes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;

    app.get(format!("{}/edit", closing(&repository)))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.patch(closing(&repository))
        .acting_as(&user)
        .json(json!({ "closes_automatically": false, "accepts_drafts_once_closed": true }))
        .await
        .assert_not_found();

    assert!(!fresh(&repository).await?.accepts_drafts_once_closed);

    Ok(())
}

#[laravel::test]
async fn a_closed_repository_takes_the_drafts_it_has_when_it_is_set_to(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let user = User::factory().create().await?;
    let mut repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let draft = Submission::start(&repository, &user).await?;

    update!(repository {
        accepts_drafts_once_closed: true
    })
    .await?;
    repository.close(&manager, &browser()).await?;

    app.get(format!("/applications/{}", draft.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.accepts_applications", false)
        .equals("repository.accepts_submissions", true)
        .equals("can.submit", true);

    // No other can be started.
    assert!(Submission::start(&repository, &user).await.is_err());

    app.post(submission(&draft)).acting_as(&user).await.assert_redirect();

    let submitted = draft.fresh().await?.expect("the application exists");

    assert_eq!(submitted.state, ApplicationState::Submitted);
    assert_eq!(submitted.team_id, fresh(&repository).await?.default_team_id);

    Ok(())
}

fn in_hours(hours: i64) -> Timestamp {
    laravel::now().plus(hours.hours()).timestamp()
}

/// What the form of the closing sends to have the repository close at the time.
fn closing_at(closes_at: Option<Timestamp>) -> serde_json::Value {
    json!({ "closes_automatically": true, "closes_at": closes_at, "accepts_drafts_once_closed": false })
}

/// A published repository that closes in an hour.
async fn closing_in_an_hour(organization: &Organization) -> laravel::Result<Repository> {
    let repository = create!(Repository::factory().published() {
        organization,
        closes_at: in_hours(1),
    })
    .await?;

    fresh(&repository).await
}

#[laravel::test]
async fn managers_set_and_remove_a_closing_time(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let draft = create!(Repository::factory() { organization: &organization }).await?;
    let published = create!(Repository::factory().published() { organization: &organization }).await?;

    for repository in [&draft, &published] {
        app.patch(closing(repository))
            .acting_as(&manager)
            .json(closing_at(Some(in_hours(1))))
            .await
            .assert_redirect();
        assert!(fresh(repository).await?.closes_at.is_some());

        // Switched off, it goes whatever the time that was picked.
        app.patch(closing(repository))
            .acting_as(&manager)
            .json(json!({
                "closes_automatically": false,
                "closes_at": in_hours(1),
                "accepts_drafts_once_closed": false,
            }))
            .await
            .assert_redirect();
        assert_eq!(fresh(repository).await?.closes_at, None);
    }

    Ok(())
}

#[laravel::test]
async fn a_closing_time_is_in_the_future(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;

    for closes_at in [None, Some(in_hours(-1)), Some(laravel::now().timestamp())] {
        app.patch(closing(&repository))
            .acting_as(&manager)
            .json(closing_at(closes_at))
            .await
            .assert_invalid(&["closes_at"]);
    }

    assert_eq!(fresh(&repository).await?.closes_at, None);

    Ok(())
}

#[laravel::test]
async fn a_closed_repository_takes_no_closing_time(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let closed = create!(Repository::factory().closed() { organization: &organization }).await?;
    let due = closing_in_an_hour(&organization).await?;

    app.travel(1.hour());

    // One whose time has passed isn't given another, which would open it again.
    for repository in [&closed, &due] {
        app.get(format!("{}/edit", closing(repository)))
            .acting_as(&manager)
            .await
            .assert_inertia()
            .equals("repository.is_closed", true);
        app.patch(closing(repository))
            .acting_as(&manager)
            .json(closing_at(Some(in_hours(1))))
            .await
            .assert_conflict();
        assert_eq!(fresh(repository).await?.closes_at, repository.closes_at);
    }

    Ok(())
}

#[laravel::test]
async fn a_repository_takes_nothing_from_its_closing_time_on(app: Application) -> laravel::Result<()> {
    let (organization, _) = organization_and_manager().await?;
    let user = User::factory().create().await?;
    let mut repository = closing_in_an_hour(&organization).await?;
    let start = format!("/start/{}", repository.path().await?.slug);
    let mut draft = Submission::start(&repository, &user).await?;
    let page = format!("/applications/{}", draft.id);

    app.get(&start)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("accepts_applications", true)
        .equals("repository.closes_at", json!(repository.closes_at));
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("repository.submission_deadline", json!(repository.closes_at));

    app.travel(1.hour());

    // The task that closes it hasn't run.
    assert_eq!(fresh(&repository).await?.state, RepositoryState::Published);
    app.get(&start)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("accepts_applications", false);
    app.post(&start).acting_as(&user).await.assert_conflict();
    app.post(submission(&draft)).acting_as(&user).await.assert_forbidden();
    assert!(draft.submit(&user, &browser()).await.is_err());

    update!(repository {
        accepts_drafts_once_closed: true
    })
    .await?;

    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("repository.submission_deadline", None::<String>)
        .equals("can.submit", true);
    app.post(&start).acting_as(&user).await.assert_conflict();
    app.post(submission(&draft)).acting_as(&user).await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn repositories_are_closed_once_their_time_has_passed(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let due = closing_in_an_hour(&organization).await?;
    let postponed = closing_in_an_hour(&organization).await?;
    let open = create!(Repository::factory().published() { organization: &organization }).await?;
    let draft = create!(Repository::factory() { organization: &organization, closes_at: in_hours(1) }).await?;

    app.patch(closing(&postponed))
        .acting_as(&manager)
        .json(closing_at(Some(in_hours(5))))
        .await
        .assert_redirect();

    Repository::close_due().await?;
    assert_eq!(fresh(&due).await?.state, RepositoryState::Published);

    app.travel(3.hours());
    Repository::close_due().await?;
    // Closed once, however often the task runs.
    Repository::close_due().await?;

    let closed = fresh(&due).await?;

    assert_eq!(closed.state, RepositoryState::Closed);
    assert_eq!(closed.closed_at, due.closes_at);
    assert_eq!(closed.closes_at, None);
    assert_eq!(fresh(&postponed).await?.state, RepositoryState::Published);
    assert_eq!(fresh(&open).await?.state, RepositoryState::Published);
    assert_eq!(fresh(&draft).await?.state, RepositoryState::Draft);

    let closures = due
        .transitions()
        .filter(RepositoryTransition::to_state.eq(RepositoryState::Closed))
        .get()
        .await?;

    assert_eq!(closures.len(), 1);
    assert_eq!(closures[0].from_state, RepositoryState::Published);
    assert_eq!(closures[0].user_id, None);
    assert_eq!(closures[0].user_agent, "redpoll (schedule)");
    assert_eq!(Some(closures[0].created_at), due.closes_at);

    Ok(())
}

#[laravel::test]
async fn a_repository_reopened_does_not_close_again_on_its_own(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let mut repository = create!(Repository::factory().with_form().published() { organization: &organization }).await?;

    // Set since the repository was read, as from another tab.
    fresh(&repository).await?.set_closing(Some(in_hours(1)), false).await?;
    repository.close(&manager, &browser()).await?;
    assert_eq!(fresh(&repository).await?.closes_at, None);

    repository.publish(&manager, &browser()).await?;
    app.travel(2.hours());
    Repository::close_due().await?;

    assert_eq!(fresh(&repository).await?.state, RepositoryState::Published);

    Ok(())
}

#[laravel::test]
async fn a_draft_is_not_published_past_its_closing_time(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let mut repository = create!(Repository::factory().with_form().with_reviewers() {
        organization: &organization,
        closes_at: in_hours(1),
    })
    .await?;
    let publication = format!("/repositories/{}/publication/create", repository.id);

    app.get(&publication)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("closing_time_has_passed", false)
        .equals("can.publish", true);

    app.travel(1.hour());

    app.get(&publication)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("closing_time_has_passed", true)
        .equals("can.publish", false);
    assert!(repository.publish(&manager, &browser()).await.is_err());

    // Its own people still try it out.
    assert!(fresh(&repository).await?.accepts_applications());

    repository.set_closing(Some(in_hours(1)), false).await?;
    repository.publish(&manager, &browser()).await?;

    let published = fresh(&repository).await?;

    assert_eq!(published.state, RepositoryState::Published);
    assert!(published.closes_at.is_some());

    Ok(())
}
