use app::http::Notice;
use app::http::handlers::{applications, sessions};
use app::models::{
    self, ApplicationOwnership, ApplicationState, Organization, Repository, RepositoryState, Team, User, UserAgent,
};
use laravel::auth::VerificationEmail;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

/// The start link of a repository the factory made, whose path is its id.
fn start(repository: &Repository) -> String {
    format!("/start/{}", repository.id)
}

fn submission(application: &models::Application) -> String {
    format!("/applications/{}/submission", application.id)
}

/// The team the factory assigns to a repository that is no longer a draft.
async fn reviewers(repository: &Repository) -> laravel::Result<Team> {
    repository.teams().query().first_or_fail().await
}

#[laravel::test]
async fn the_start_page_presents_the_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let repository = create!(Repository::factory().published() {
        name: "Research grant",
        description: "For early-career researchers.",
    })
    .await?;

    app.get(start(&repository))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Create")
        .equals("is_filled_in", false)
        .equals("repository.name", "Research grant")
        .equals("repository.description", "For early-career researchers.");

    Ok(())
}

#[laravel::test]
async fn an_unknown_start_link_is_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/start/nowhere").acting_as(&user).await.assert_not_found();
    app.get("/start/01a25d32-f134-7806-80d2-54ecd39bb256")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post("/start/nowhere").acting_as(&user).await.assert_not_found();

    app.assert_database_count("applications", 0).await;

    Ok(())
}

#[laravel::test]
async fn guests_sign_in_before_starting(app: Application) -> laravel::Result<()> {
    let repository = Repository::factory().published().create().await?;

    app.get(start(&repository))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Create")
        .equals("auth.user", ())
        .equals("repository.name", repository.name.as_str());
    app.post(start(&repository))
        .await
        .assert_redirect_to_route(sessions::create, ());

    app.assert_database_count("applications", 0).await;

    Ok(())
}

#[laravel::test]
async fn signing_in_leads_back_to_the_start_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = user.two_factor.as_ref().expect("the user has it on").current_code();
    let repository = Repository::factory().published().create().await?;
    let page = format!("{}?answers%5Br574%5D=Paris", start(&repository));

    let guest = app.get(&page).await;
    let challenged = app
        .post("/signin")
        .with_cookies_from(&guest)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    app.post("/signin/two-factor")
        .with_cookies_from(&challenged)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to(&page);

    Ok(())
}

/// Whether there is a draft is for its own people to know.
#[laravel::test]
async fn a_guest_signs_in_to_see_what_a_draft_or_an_unknown_link_leads_to(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let draft = Repository::factory().create().await?;

    for page in [start(&draft), "/start/nowhere".to_owned()] {
        let guest = app.get(&page).await;
        guest.assert_redirect_to_route(sessions::create, ());

        app.post("/signin")
            .with_cookies_from(&guest)
            .form([("email", user.email.as_str()), ("password", "password")])
            .await
            .assert_redirect_to(&page);
        app.get(&page).acting_as(&user).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn a_closed_start_page_is_not_where_signing_in_leads(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let closed = Repository::factory().closed().create().await?;

    let guest = app.get(start(&closed)).await;
    guest.assert_ok();

    app.post("/signin")
        .with_cookies_from(&guest)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to_route(applications::index, ());

    Ok(())
}

#[laravel::test]
async fn signing_up_leads_back_to_the_start_page(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let repository = Repository::factory().published().create().await?;
    // It keeps the answers the link has.
    let page = format!("{}?answers%5Br574%5D=Paris", start(&repository));

    let guest = app.get(&page).await;

    app.post("/signup")
        .with_cookies_from(&guest)
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .await
        .assert_redirect_to(&page);

    Ok(())
}

#[laravel::test]
async fn an_unverified_user_starts_an_application(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let repository = Repository::factory().published().create().await?;
    let published = repository
        .published_revision()
        .first()
        .await?
        .expect("a published repository has a published revision");

    app.post(start(&repository))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Show")
        .equals("application.state", "draft")
        .flash("notice", Notice::ApplicationStarted);

    let application = models::Application::with_owner(&user).first_or_fail().await?;

    assert_eq!(application.state, ApplicationState::Draft);
    assert_eq!(application.repository_revision_id, published.id);

    // The user who starts an application is its first and only owner.
    let owners = application.ownerships().get().await?;

    assert_eq!(owners.len(), 1);
    assert_eq!(owners[0].user_id, user.id);

    Ok(())
}

#[laravel::test]
async fn an_application_to_an_unpublished_repository_joins_its_draft_revision(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    let draft = repository.draft_revision().first_or_fail().await?;

    app.post(start(&repository)).acting_as(&user).await.assert_redirect();

    let application = models::Application::with_owner(&user).first_or_fail().await?;

    assert_eq!(application.repository_revision_id, draft.id);

    Ok(())
}

#[laravel::test]
async fn a_draft_takes_applications_from_its_own_people_only(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let reviewer = User::factory().create().await?;
    let bystander = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let mut repository = create!(Repository::factory().with_form() { organization: &organization }).await?;

    let reviewers = create!(Team::factory().with_member(&reviewer) { organization: &organization }).await?;
    repository.assign(&reviewers).await?;
    // A team of the organization that isn't assigned to the repository.
    create!(Team::factory().with_member(&bystander) { organization: &organization }).await?;

    // To anyone else, the draft isn't there yet.
    for outsider in [&bystander, &stranger] {
        app.get(start(&repository)).acting_as(outsider).await.assert_not_found();
        app.post(start(&repository))
            .acting_as(outsider)
            .await
            .assert_not_found();
    }

    app.assert_database_count("applications", 0).await;

    // The members of its organization and of its teams try it out.
    for insider in [&manager, &reviewer] {
        app.get(start(&repository)).acting_as(insider).await.assert_ok();
        app.post(start(&repository)).acting_as(insider).await.assert_redirect();
    }

    app.assert_database_count("applications", 2).await;

    // Published, the repository is for everyone.
    repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    app.get(start(&repository)).acting_as(&stranger).await.assert_ok();
    app.post(start(&repository))
        .acting_as(&stranger)
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_repository_closed_since_it_was_read_takes_no_application(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let mut closed = repository.fresh().await?.expect("the repository");
    update!(closed {
        state: RepositoryState::Closed
    })
    .await?;

    assert!(models::Application::start(&repository, &user).await.is_err());
    app.assert_database_count("applications", 0).await;

    Ok(())
}

#[laravel::test]
async fn starting_applications_is_throttled(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;

    for _ in 0..6 {
        app.post(start(&repository)).acting_as(&user).await.assert_redirect();
    }

    app.post(start(&repository))
        .acting_as(&user)
        .await
        .assert_too_many_requests();

    assert_eq!(models::Application::with_owner(&user).count().await?, 6);

    // The limit is each user's own.
    app.post(start(&repository)).acting_as(&other).await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_closed_repository_accepts_no_applications(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let closed = Repository::factory().closed().create().await?;
    let published = Repository::factory().published().create().await?;

    app.get(start(&closed))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Create")
        .equals("accepts_applications", false);

    app.post(start(&closed)).acting_as(&user).await.assert_conflict();

    app.assert_database_count("applications", 0).await;

    app.get(start(&published))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("accepts_applications", true);

    Ok(())
}

#[laravel::test]
async fn a_user_can_start_several_applications(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;

    for _ in 0..2 {
        app.post(start(&repository)).acting_as(&user).await.assert_redirect();
    }

    assert_eq!(models::Application::with_owner(&user).count().await?, 2);
    app.assert_database_count("application_ownerships", 2).await;

    Ok(())
}

#[laravel::test]
async fn users_see_only_the_applications_they_own(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let someone_else = User::factory().create().await?;
    let organization = create!(Organization::factory() { name: "Science Fund" }).await?;
    let repository = create!(Repository::factory().published() {
        organization: &organization,
        name: "Research grant",
    })
    .await?;

    let mine = models::Application::start(&repository, &user).await?;
    models::Application::start(&repository, &someone_else).await?;

    app.get("/applications")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Index")
        .has_count("applications.data", 1)
        .equals("applications.data.0.id", mine.id.to_string())
        .equals("applications.data.0.short_id", mine.short_id.as_str())
        .equals("applications.data.0.state", "draft")
        .equals("applications.data.0.repository", "Research grant")
        .equals("applications.data.0.organization", "Science Fund");

    Ok(())
}

#[laravel::test]
async fn users_read_their_applications_a_page_at_a_time(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;

    let list = route!(applications::index)?;

    let oldest = models::Application::start(&repository, &user).await?;
    app.travel(1.minute());

    for _ in 0..25 {
        models::Application::start(&repository, &user).await?;
    }

    // The latest come first, and the page says where the next one is.
    app.get("/applications")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("applications.data", 25)
        .equals("applications.total", 26)
        .equals("applications.current_page", 1)
        .equals("applications.last_page", 2)
        .equals("applications.prev_page_url", Value::Null)
        .equals("applications.next_page_url", format!("{list}?page=2"));

    app.get("/applications?page=2")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("applications.data", 1)
        .equals("applications.data.0.id", oldest.id.to_string())
        .equals("applications.prev_page_url", format!("{list}?page=1"))
        .equals("applications.next_page_url", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_header_links_to_the_lists_that_have_something_in_them(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let team = Team::factory().with_member(&user).create().await?;
    let repository = create!(Repository::factory() { organization_id: team.organization_id }).await?;

    // A team alone gives the user no repository yet.
    app.get("/applications")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("navigation.repositories", false)
        .equals("navigation.applications", false);

    repository.assign(&team).await?;
    models::Application::start(&repository, &user).await?;

    app.get("/applications")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("navigation.repositories", true)
        .equals("navigation.applications", true);

    Ok(())
}

#[laravel::test]
async fn an_application_only_answers_a_revision_of_its_repository(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut application = models::Application::start(&Repository::factory().create().await?, &user).await?;
    let other = Repository::factory().create().await?.active_revision_id().await?;

    let refused = update!(application {
        repository_revision_id: other
    })
    .await;
    let refusal = format!("{:?}", refused.expect_err("a revision of another repository"));

    assert!(
        refusal.contains("applications_repository_revision_id_repository_id_foreign"),
        "{refusal}"
    );

    Ok(())
}

#[laravel::test]
async fn a_repository_with_applications_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let mut repository = create!(Repository::factory() { organization: &organization }).await?;
    let applicant = User::factory().create().await?;

    models::Application::start(&repository, &applicant).await?;

    // Closed, so that only its application stands in the way of deleting it.
    update!(repository {
        state: RepositoryState::Closed
    })
    .await?;

    let page = format!("/repositories/{}", repository.id);

    app.get(format!("{page}/edit"))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_applications", true)
        .equals("can.delete", false);

    app.delete(&page).acting_as(&manager).await.assert_forbidden();

    app.assert_model_exists(&repository).await;
    assert_eq!(ApplicationOwnership::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn an_owner_sees_their_application(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let organization = create!(Organization::factory() { name: "Science Fund" }).await?;
    let repository = create!(Repository::factory().published() {
        organization: &organization,
        name: "Research grant",
        description: "For early-career researchers.",
    })
    .await?;
    let application = models::Application::start(&repository, &user).await?;

    app.get(format!("/applications/{}", application.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Show")
        .equals("application.id", application.id.to_string())
        .equals("application.short_id", application.short_id.as_str())
        .equals("application.state", "draft")
        .equals("application.submitted_at", ())
        .equals("application.team", ())
        .equals("repository.name", "Research grant")
        .equals("repository.description", "For early-career researchers.")
        .equals("repository.accepts_applications", true)
        .equals("organization.name", "Science Fund")
        .equals("repository.has_default_team", true)
        .equals("can.submit", true);

    Ok(())
}

#[laravel::test]
async fn an_application_is_hidden_from_those_who_do_not_own_it(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let applicant = User::factory().create().await?;
    let application = models::Application::start(&repository, &applicant).await?;
    let page = format!("/applications/{}", application.id);

    app.get(&page).await.assert_redirect_to_route(sessions::create, ());
    app.get(&page).acting_as(&manager).await.assert_not_found();
    app.post(format!("{page}/submission"))
        .acting_as(&manager)
        .await
        .assert_not_found();

    assert_eq!(application.fresh().await?.unwrap().state, ApplicationState::Draft);

    Ok(())
}

#[laravel::test]
async fn an_owner_submits_their_draft(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;
    // It goes to the repository's default team.
    let rockets =
        create!(Team::factory().with_member(&User::factory().create().await?) { organization_id: repository.organization_id, name: "Rockets" })
            .await?;
    repository.assign(&rockets).await?;
    repository.make_default(&rockets).await?;

    app.travel(1.day());

    // The applicant is thanked on a page of its own, which links back to the application.
    app.post(submission(&application))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Submission")
        .url(&submission(&application))
        .equals("application.id", application.id.to_string())
        .equals("repository.name", repository.name.as_str())
        .missing_flash("notice");

    app.get(format!("/applications/{}", application.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Applications/Show")
        .equals("application.state", "submitted")
        .equals("application.team", "Rockets")
        .equals("can.submit", false);

    let submitted = application.fresh().await?.unwrap();

    assert_eq!(submitted.state, ApplicationState::Submitted);
    assert_eq!(submitted.team_id, Some(rockets.id));
    assert_eq!(submitted.submitted_by_id, Some(user.id));
    assert!(submitted.submitted_at.unwrap() > submitted.created_at);
    // A draft isn't submitted on any revision; once submitted, on the one it answers.
    assert_eq!(application.submitted_repository_revision_id, None);
    assert_eq!(
        submitted.submitted_repository_revision_id,
        Some(submitted.repository_revision_id)
    );

    Ok(())
}

#[laravel::test]
async fn a_draft_is_submitted_once_its_owner_has_confirmed_their_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;
    let page = format!("/applications/{}", application.id);

    // They fill it in all the same.
    app.get(&page)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_confirmed_email", false)
        .equals("can.write", true);
    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    assert_eq!(application.fresh().await?.unwrap().state, ApplicationState::Draft);

    // Asking for a new link leaves them on the page of the draft.
    app.post("/verify-email")
        .acting_as(&user)
        .from(&page)
        .await
        .assert_redirect_to(&page);
    let link = mail.queued::<VerificationEmail>()[0].mailable().url.clone();
    app.get(&link).acting_as(&user).await.assert_redirect();
    let user = user.fresh().await?.expect("the user");

    app.get(&page)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("has_confirmed_email", true);
    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_redirect_to(submission(&application));

    assert_eq!(application.fresh().await?.unwrap().state, ApplicationState::Submitted);

    Ok(())
}

#[laravel::test]
async fn a_submission_is_logged_as_a_transition(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let mut application = models::Application::start(&repository, &user).await?;

    // Starting an application is no transition.
    assert_eq!(application.transitions().count().await?, 0);

    app.travel(1.day());

    app.post(submission(&application))
        .acting_as(&user)
        .header("user-agent", "Mozilla/5.0 (Macintosh) Firefox/140.0")
        .await
        .assert_redirect();

    let submitted = application.fresh().await?.unwrap();
    let transitions = application.transitions().get().await?;

    assert_eq!(transitions.len(), 1);
    assert_eq!(transitions[0].from_state, ApplicationState::Draft);
    assert_eq!(transitions[0].to_state, ApplicationState::Submitted);
    assert_eq!(transitions[0].user_id, Some(user.id));
    assert_eq!(transitions[0].repository_revision_id, submitted.repository_revision_id);
    assert_eq!(transitions[0].user_agent, "Mozilla/5.0 (Macintosh) Firefox/140.0");
    assert_eq!(Some(transitions[0].created_at), submitted.submitted_at);

    // A submission that is refused is none either.
    assert!(application.submit(&user, &UserAgent::new("Firefox")).await.is_err());
    assert_eq!(application.transitions().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_transition_made_from_who_knows_what_says_so(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;

    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(application.transitions().first_or_fail().await?.user_agent, "unknown");

    Ok(())
}

#[laravel::test]
async fn a_transition_keeps_the_start_of_a_long_user_agent(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;

    app.post(submission(&application))
        .acting_as(&user)
        .header("user-agent", "a".repeat(10_000))
        .await
        .assert_redirect();

    assert_eq!(
        application.transitions().first_or_fail().await?.user_agent,
        "a".repeat(500)
    );

    Ok(())
}

#[laravel::test]
async fn an_application_is_submitted_only_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let mut application = models::Application::start(&repository, &user).await?;

    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_redirect();

    let first = application.fresh().await?.unwrap().submitted_at;

    app.travel(1.day());
    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_forbidden();

    assert_eq!(application.fresh().await?.unwrap().submitted_at, first);

    // Past the policy, as two submissions sent at once would be.
    assert!(application.submit(&user, &UserAgent::new("Firefox")).await.is_err());

    assert_eq!(application.fresh().await?.unwrap().submitted_at, first);

    Ok(())
}

#[laravel::test]
async fn a_draft_cannot_be_submitted_to_a_closed_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;

    update!(repository {
        state: RepositoryState::Closed,
        closed_at: laravel::now(),
    })
    .await?;

    app.get(format!("/applications/{}", application.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.accepts_applications", false)
        .equals("repository.accepts_submissions", false)
        .equals("can.submit", false);

    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_forbidden();

    assert_eq!(application.fresh().await?.unwrap().state, ApplicationState::Draft);

    Ok(())
}

#[laravel::test]
async fn a_user_who_submitted_an_application_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let draft = models::Application::start(&repository, &user).await?;
    let mut submitted = models::Application::start(&repository, &user).await?;

    submitted.submit(&user, &UserAgent::new("Firefox")).await?;

    assert!(user.clone().delete().await.is_err());
    app.assert_model_exists(&user).await;

    // Nothing ties the user to the platform once the application is gone; a draft never does.
    submitted.delete().await?;
    user.clone().delete().await?;

    app.assert_model_missing(&user).await;
    app.assert_model_exists(&draft).await;

    Ok(())
}

#[laravel::test]
async fn an_application_waits_for_its_repository_to_have_a_team(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    // A draft takes applications before any team is assigned to it.
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    let application = models::Application::start(&repository, &user).await?;

    app.get(format!("/applications/{}", application.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("repository.has_default_team", false)
        .equals("can.submit", true);

    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_conflict();

    // The first team assigned becomes the default one.
    let team = create!(Team::factory() { organization_id: repository.organization_id }).await?;
    repository.assign(&team).await?;

    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(application.fresh().await?.unwrap().team_id, Some(team.id));

    Ok(())
}

#[laravel::test]
async fn a_team_keeps_the_applications_submitted_to_it(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let applicant = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let anvils = reviewers(&repository).await?;
    // Another team with a member, made the default one, which an application goes to.
    let rockets =
        create!(Team::factory().with_member(&manager) { organization: &organization, name: "Rockets" }).await?;
    repository.assign(&rockets).await?;
    repository.make_default(&rockets).await?;

    let mut application = models::Application::start(&repository, &applicant).await?;
    application.submit(&applicant, &UserAgent::new("Firefox")).await?;
    // Neither a draft nor what was submitted to another repository counts.
    models::Application::start(&repository, &applicant).await?;
    let elsewhere = create!(Repository::factory().published() { organization: &organization }).await?;
    elsewhere.assign(&rockets).await?;
    elsewhere.make_default(&rockets).await?;
    models::Application::start(&elsewhere, &applicant)
        .await?
        .submit(&applicant, &UserAgent::new("Firefox"))
        .await?;

    // Once no longer the default, the team its application went to still stays.
    repository.make_default(&anvils).await?;

    let teams = format!("/repositories/{}/teams", repository.id);

    app.get(&teams)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("teams", 2)
        .equals("teams.0.id", anvils.id)
        .equals("teams.0.applications_count", 0)
        .equals("teams.1.name", "Rockets")
        .equals("teams.1.applications_count", 1)
        .equals("teams.1.can_remove", false);

    app.delete(format!("{teams}/{}", rockets.id))
        .acting_as(&manager)
        .await
        .assert_conflict();

    assert!(repository.has_team(&rockets).await?);

    // Nor can the team be deleted from under them.
    app.delete(format!("/teams/{}", rockets.id))
        .acting_as(&manager)
        .await
        .assert_forbidden();

    Ok(())
}
