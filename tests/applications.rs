use app::http::handlers::{applications, sessions};
use app::models::{
    self, ApplicationOwnership, ApplicationState, Organization, Repository, RepositoryState, Team, User, UserAgent,
};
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
        .equals("path", repository.id.to_string())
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
        .assert_redirect_to_route(sessions::create, ());
    app.post(start(&repository))
        .await
        .assert_redirect_to_route(sessions::create, ());

    app.assert_database_count("applications", 0).await;

    Ok(())
}

#[laravel::test]
async fn signing_up_leads_back_to_the_start_page(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let repository = Repository::factory().published().create().await?;
    let page = route!(app::http::handlers::applications::create, repository.id.to_string())?;

    let guest = app.get(start(&repository)).await;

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
        .flash("notice", "application_started");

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
    repository.teams().attach(&reviewers).await?;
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

    repository.teams().attach(&team).await?;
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
        .equals("application.state", "draft")
        .equals("application.submitted_at", ())
        .equals("application.team", ())
        .equals("repository.name", "Research grant")
        .equals("repository.description", "For early-career researchers.")
        .equals("repository.accepts_applications", true)
        .equals("organization.name", "Science Fund")
        // The teams it can be submitted to.
        .has_count("teams", 1)
        .equals("teams.0.id", reviewers(&repository).await?.id)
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
    let user = User::factory().unverified().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;
    // The applicant picks one of the repository's teams.
    let rockets = create!(Team::factory() { organization_id: repository.organization_id, name: "Rockets" }).await?;
    repository.teams().attach(&rockets).await?;

    app.travel(1.day());

    // The applicant is thanked on a page of its own, which links back to the application.
    app.post(submission(&application))
        .acting_as(&user)
        .form([("team_id", rockets.id.to_string())])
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
        .has_count("teams", 0)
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
async fn a_submission_is_logged_as_a_transition(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let mut application = models::Application::start(&repository, &user).await?;
    let team = reviewers(&repository).await?;

    // Starting an application is no transition.
    assert_eq!(application.transitions().count().await?, 0);

    app.travel(1.day());

    app.post(submission(&application))
        .acting_as(&user)
        .header("user-agent", "Mozilla/5.0 (Macintosh) Firefox/140.0")
        .form([("team_id", team.id.to_string())])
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
    assert!(
        application
            .submit(&user, &UserAgent::new("Firefox"), &team)
            .await
            .is_err()
    );
    assert_eq!(application.transitions().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_transition_made_from_who_knows_what_says_so(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;
    let team = reviewers(&repository).await?;

    app.post(submission(&application))
        .acting_as(&user)
        .form([("team_id", team.id.to_string())])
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
    let team = reviewers(&repository).await?;

    app.post(submission(&application))
        .acting_as(&user)
        .header("user-agent", "a".repeat(10_000))
        .form([("team_id", team.id.to_string())])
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
    let team = reviewers(&repository).await?;
    let choice = [("team_id", team.id.to_string())];

    app.post(submission(&application))
        .acting_as(&user)
        .form(choice.clone())
        .await
        .assert_redirect();

    let first = application.fresh().await?.unwrap().submitted_at;

    app.travel(1.day());
    app.post(submission(&application))
        .acting_as(&user)
        .form(choice)
        .await
        .assert_forbidden();

    assert_eq!(application.fresh().await?.unwrap().submitted_at, first);

    // Past the policy, as two submissions sent at once would be.
    assert!(
        application
            .submit(&user, &UserAgent::new("Firefox"), &team)
            .await
            .is_err()
    );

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
        .equals("can.submit", false);

    app.post(submission(&application))
        .acting_as(&user)
        .form([("team_id", reviewers(&repository).await?.id.to_string())])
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

    submitted
        .submit(&user, &UserAgent::new("Firefox"), &reviewers(&repository).await?)
        .await?;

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
async fn an_application_is_submitted_to_a_team_of_its_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = models::Application::start(&repository, &user).await?;
    // A team of the same organization that the repository isn't assigned to.
    let unassigned = create!(Team::factory() { organization_id: repository.organization_id }).await?;
    let elsewhere = Team::factory().create().await?;

    app.post(submission(&application))
        .acting_as(&user)
        .await
        .assert_invalid(&["team_id"]);

    for team in [&unassigned, &elsewhere] {
        app.post(submission(&application))
            .acting_as(&user)
            .form([("team_id", team.id.to_string())])
            .await
            .assert_invalid(&["team_id"]);
    }

    let unchanged = application.fresh().await?.unwrap();

    assert_eq!(unchanged.state, ApplicationState::Draft);
    assert_eq!(unchanged.team_id, None);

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
        .has_count("teams", 0)
        .equals("can.submit", true);

    let team = create!(Team::factory() { organization_id: repository.organization_id }).await?;
    repository.teams().attach(&team).await?;

    app.post(submission(&application))
        .acting_as(&user)
        .form([("team_id", team.id.to_string())])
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
    // Another team with a member, so that the repository could do without either.
    let rockets =
        create!(Team::factory().with_member(&manager) { organization: &organization, name: "Rockets" }).await?;
    repository.teams().attach(&rockets).await?;

    let mut application = models::Application::start(&repository, &applicant).await?;
    application
        .submit(&applicant, &UserAgent::new("Firefox"), &rockets)
        .await?;

    let teams = format!("/repositories/{}/teams", repository.id);

    app.get(&teams)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("teams", 2);

    app.delete(format!("{teams}/{}", rockets.id))
        .acting_as(&manager)
        .await
        .assert_conflict();

    assert!(repository.has_team(&rockets).await?);

    // The team its applications went to stays; the other one can go.
    app.delete(format!("{teams}/{}", anvils.id))
        .acting_as(&manager)
        .await
        .assert_redirect();

    app.get(&teams)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("teams", 1)
        .equals("teams.0.name", "Rockets")
        .equals("teams.0.has_applications", true)
        .equals("teams.0.can_remove", false);

    // Nor can the team be deleted from under them.
    app.delete(format!("/teams/{}", rockets.id))
        .acting_as(&manager)
        .await
        .assert_forbidden();

    Ok(())
}
