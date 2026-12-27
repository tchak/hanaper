use app::http::Notice;
use app::mail::{Moment, RepositoryClosing};
use app::models::closing::warn_draft_owners;
use app::models::{
    Application as Submission, ApplicationChangeset, ApplicationOwnership, ApplicationState, Locale, Organization,
    Repository, RepositoryState, RepositoryTransition, User, UserAgent,
};
use laravel::mail;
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

/// A published repository that closes in as many days.
async fn closing_in_days(days: i64) -> laravel::Result<Repository> {
    let repository = create!(Repository::factory().published() {
        name: "Research grant",
        closes_at: in_hours(days * 24),
    })
    .await?;

    fresh(&repository).await
}

#[laravel::test]
async fn the_owners_of_a_draft_are_told_once_a_week_before_it_closes(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = create!(User::factory() { email: "abigail@example.com" }).await?;
    let other = create!(User::factory() { email: "camille@example.com", locale: Locale::Fr }).await?;
    let unconfirmed = User::factory().unverified().create().await?;
    let repository = closing_in_days(10).await?;
    let draft = Submission::start(&repository, &owner).await?;
    for user in [&other, &unconfirmed] {
        create!(ApplicationOwnership {
            application: &draft,
            user
        })
        .await?;
    }
    // Nobody is there to be told of this one, at an address they confirmed.
    Submission::start(&repository, &unconfirmed).await?;
    let written_at = ApplicationChangeset::draft_of(&draft).await?.updated_at;

    app.travel(2.days());
    warn_draft_owners().await?;
    mail.assert_nothing_sent();

    app.travel(1.day());
    warn_draft_owners().await?;
    app.travel(1.day());
    warn_draft_owners().await?;

    let closes_at = Moment(repository.closes_at.expect("it closes")).to_string();
    mail.assert_queued_times::<RepositoryClosing>(2);
    mail.assert_queued_where::<RepositoryClosing>(|queued| {
        queued.has_to(&owner.email)
            && queued.subject() == "Research grant closes soon: your application has yet to be submitted"
            && queued.html().unwrap_or_default().contains(&closes_at)
    });
    mail.assert_queued_where::<RepositoryClosing>(|queued| {
        queued.has_to(&other.email) && queued.html().unwrap_or_default().contains(r#"lang="fr""#)
    });

    // It is no write to the draft, which would be kept for longer.
    assert_eq!(ApplicationChangeset::draft_of(&draft).await?.updated_at, written_at);

    Ok(())
}

#[laravel::test]
async fn a_draft_whose_owners_cannot_be_told_leaves_the_others_to_be(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let repository = closing_in_days(5).await?;
    // No email can be written to such an address.
    let unreachable = create!(User::factory() { email: "nobody" }).await?;
    let owner = User::factory().create().await?;
    let untold = Submission::start(&repository, &unreachable).await?;
    let told = Submission::start(&repository, &owner).await?;

    assert!(warn_draft_owners().await.is_err());

    mail.assert_queued_times::<RepositoryClosing>(1);
    mail.assert_queued_where::<RepositoryClosing>(|queued| queued.has_to(&owner.email));
    assert_eq!(
        told.fresh().await?.expect("the draft").closing_warned_of,
        repository.closes_at
    );
    assert_eq!(untold.fresh().await?.expect("the draft").closing_warned_of, None);

    Ok(())
}

#[laravel::test]
async fn the_owners_of_a_draft_are_told_again_of_another_closing_time(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let owner = User::factory().create().await?;
    let repository = closing_in_days(5).await?;
    Submission::start(&repository, &owner).await?;

    warn_draft_owners().await?;
    mail.assert_queued_times::<RepositoryClosing>(1);

    // Put off for long, it is told when it gets near again.
    repository.set_closing(Some(in_hours(20 * 24)), false).await?;
    warn_draft_owners().await?;
    mail.assert_queued_times::<RepositoryClosing>(1);
    app.travel(14.days());
    warn_draft_owners().await?;
    warn_draft_owners().await?;
    mail.assert_queued_times::<RepositoryClosing>(2);

    Ok(())
}

#[laravel::test]
async fn only_those_a_closing_shuts_out_are_told_of_it(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let manager = User::factory().create().await?;

    // Submitted already.
    let repository = closing_in_days(5).await?;
    Submission::start(&repository, &owner)
        .await?
        .submit(&owner, &browser())
        .await?;

    // Can still be submitted afterwards.
    let lenient = closing_in_days(5).await?;
    Submission::start(&lenient, &owner).await?;
    lenient.set_closing(lenient.closes_at, true).await?;

    // Closes when it is told to, or did already.
    let open = closing_in_days(5).await?;
    Submission::start(&open, &owner).await?;
    open.set_closing(None, false).await?;
    let mut closed = closing_in_days(5).await?;
    Submission::start(&closed, &owner).await?;
    closed.close(&manager, &browser()).await?;

    // The task that closes it hasn't run.
    let due = closing_in_days(1).await?;
    Submission::start(&due, &owner).await?;
    let mail = mail::fake();
    app.travel(1.day());
    assert_eq!(fresh(&due).await?.state, RepositoryState::Published);

    warn_draft_owners().await?;
    mail.assert_nothing_sent();

    Ok(())
}
