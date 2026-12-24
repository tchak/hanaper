use app::http::Notice;
use app::http::handlers::{organizations, teams};
use app::models::{self, Organization, Repository, Team, TeamInvitation, User, UserAgent, invitation};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_see_only_the_teams_they_belong_to(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let acme = create!(Organization::factory().with_member(&user) { name: "Acme" }).await?;

    create!(Team::factory().with_member(&user) { organization: &acme, name: "Rockets" }).await?;
    create!(Team::factory().with_member(&user) { name: "Anvils", description: "Heavy things." }).await?;
    // Managing a team's organization doesn't make someone a member of the team.
    create!(Team::factory() { organization: &acme, name: "Magnets" }).await?;

    app.get("/teams")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Teams/Index")
        .has_count("teams", 2)
        .equals("teams.0.name", "Anvils")
        .equals("teams.0.description", "Heavy things.")
        .equals("teams.1.name", "Rockets")
        .equals("teams.1.organization", "Acme");

    Ok(())
}

#[laravel::test]
async fn users_see_how_many_members_repositories_and_applications_their_teams_have(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let applicant = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    let team =
        create!(Team::factory().with_member(&user).with_member(&applicant) { organization: &organization }).await?;
    let grant = create!(Repository::factory().published() { organization: &organization }).await?;
    let survey = create!(Repository::factory() { organization: &organization }).await?;
    grant.assign(&team).await?;
    grant.make_default(&team).await?;
    survey.assign(&team).await?;

    models::Application::start(&grant, &applicant)
        .await?
        .submit(&applicant, &UserAgent::new("Firefox"))
        .await?;
    // A draft has no team yet.
    models::Application::start(&grant, &applicant).await?;

    app.get("/teams")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("teams", 1)
        .equals("teams.0.members_count", 2)
        .equals("teams.0.repositories_count", 2)
        .equals("teams.0.applications_count", 1);

    Ok(())
}

#[laravel::test]
async fn organization_members_create_teams_without_joining_them(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let path = format!("/organizations/{}/teams", organization.id);

    app.get(format!("{path}/create"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Teams/Create")
        .equals("organization.id", organization.id);

    let response = app
        .post(&path)
        .acting_as(&user)
        .form([("name", "Rockets"), ("description", "To the moon.")])
        .await;

    let team = Team::first_where(Team::name.eq("Rockets"))
        .await?
        .expect("the team is created");

    response.assert_redirect_to_route(teams::show, &team);

    assert_eq!(team.organization_id, organization.id);
    assert_eq!(team.description.as_deref(), Some("To the moon."));

    app.assert_database_count("team_memberships", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_team_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    app.post(format!("/organizations/{}/teams", organization.id))
        .acting_as(&user)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("teams", 0).await;

    Ok(())
}

#[laravel::test]
async fn only_organization_members_create_teams(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    // Belonging to one of the organization's teams isn't belonging to the organization.
    create!(Team::factory().with_member(&stranger) { organization: &organization }).await?;

    let path = format!("/organizations/{}/teams", organization.id);

    app.get(format!("{path}/create"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(&path)
        .acting_as(&stranger)
        .form([("name", "Rockets")])
        .await
        .assert_not_found();

    app.assert_database_count("teams", 1).await;

    Ok(())
}

#[laravel::test]
async fn organization_members_see_a_team_and_can_manage_it(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let member = create!(User::factory() { email: "taylor@example.com" }).await?;
    let organization = create!(Organization::factory().with_member(&manager) { name: "Acme" }).await?;
    let team = create!(Team::factory().with_member(&member) { organization: &organization, name: "Rockets" }).await?;

    create!(TeamInvitation::factory() { team: &team, email: "abigail@example.com" }).await?;
    create!(TeamInvitation::factory().expired() { team: &team, email: "zoe@example.com" }).await?;

    app.get(format!("/teams/{}", team.id))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Teams/Show")
        .equals("team.name", "Rockets")
        .equals("organization.name", "Acme")
        .equals("can.update", true)
        .has_count("members", 1)
        .equals("members.0.email", "taylor@example.com")
        .equals("members.0.user_id", member.id)
        .missing("members.0.user")
        .has_count("invitations", 2)
        .equals("invitations.0.email", "abigail@example.com")
        .equals("invitations.0.expired", false)
        .equals("invitations.1.expired", true);

    Ok(())
}

#[laravel::test]
async fn team_members_see_their_team_but_cannot_manage_it(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&member) { name: "Rockets" }).await?;
    let path = format!("/teams/{}", team.id);

    create!(TeamInvitation::factory() { team: &team }).await?;

    app.get(&path)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Teams/Show")
        .equals("can.update", false)
        .has_count("members", 1)
        .has_count("invitations", 0);

    app.get(format!("{path}/edit"))
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.patch(&path)
        .acting_as(&member)
        .form([("name", "Fireworks")])
        .await
        .assert_forbidden();

    app.assert_database_has("teams", json!({ "id": team.id, "name": "Rockets" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn strangers_cannot_see_or_change_a_team(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let team = create!(Team::factory() { name: "Rockets" }).await?;
    let path = format!("/teams/{}", team.id);

    app.get(&path).acting_as(&stranger).await.assert_not_found();
    app.get(format!("{path}/edit"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.patch(&path)
        .acting_as(&stranger)
        .form([("name", "Fireworks")])
        .await
        .assert_not_found();

    app.assert_database_has("teams", json!({ "id": team.id, "name": "Rockets" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn organization_members_can_rename_and_describe_a_team(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let team = create!(Team::factory() { organization: &organization, name: "Rockets" }).await?;
    let path = format!("/teams/{}", team.id);

    app.get(format!("{path}/edit"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Teams/Edit")
        .equals("team.name", "Rockets")
        .equals("organization.id", organization.id);

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "Fireworks"), ("description", "Smaller rockets.")])
        .await
        .assert_redirect_to_route(teams::show, &team);

    app.assert_database_has(
        "teams",
        json!({ "id": team.id, "name": "Fireworks", "description": "Smaller rockets." }),
    )
    .await;

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn an_organization_lists_its_teams(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    let rockets = create!(Team::factory().with_member(&user) { organization: &organization, name: "Rockets" }).await?;
    create!(Team::factory() { organization: &organization, name: "Anvils" }).await?;
    Team::factory().create().await?;
    // A draft takes applications, which go to its first team.
    let grant = create!(Repository::factory() { organization: &organization }).await?;
    grant.assign(&rockets).await?;
    models::Application::start(&grant, &user)
        .await?
        .submit(&user, &UserAgent::new("Firefox"))
        .await?;

    app.get(format!("/organizations/{}/teams", organization.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Teams")
        .has_count("teams", 2)
        .equals("teams.0.name", "Anvils")
        .equals("teams.0.members_count", 0)
        .equals("teams.0.repositories_count", 0)
        .equals("teams.0.applications_count", 0)
        .equals("teams.1.name", "Rockets")
        .equals("teams.1.members_count", 1)
        .equals("teams.1.repositories_count", 1)
        .equals("teams.1.applications_count", 1);

    Ok(())
}

#[laravel::test]
async fn organization_members_delete_a_team_nobody_uses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    // Someone invited hasn't joined yet.
    create!(TeamInvitation {
        team: &team,
        email: "taylor@example.com",
        expires_at: invitation::expiry(),
    })
    .await?;

    app.get(format!("/teams/{}/edit", team.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can.delete", true);

    app.delete(format!("/teams/{}", team.id))
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Teams")
        .url(&format!("/organizations/{}/teams", organization.id))
        .has_count("teams", 0)
        .flash("notice", Notice::TeamDeleted);

    app.assert_model_missing(&team).await;
    app.assert_database_count("team_invitations", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_team_with_members_or_repositories_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let staffed = create!(Team::factory().with_member(&user) { organization: &organization }).await?;
    let assigned = create!(Team::factory() { organization: &organization }).await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    repository.assign(&assigned).await?;

    for team in [&staffed, &assigned] {
        app.get(format!("/teams/{}/edit", team.id))
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("can.delete", false);

        app.delete(format!("/teams/{}", team.id))
            .acting_as(&user)
            .await
            .assert_forbidden();

        app.assert_model_exists(team).await;
    }

    // Once nothing depends on the team any more, it can go. A repository's default team leaves
    // along with the repository.
    repository.delete_and_release_paths().await?;

    app.delete(format!("/teams/{}", assigned.id))
        .acting_as(&user)
        .await
        .assert_redirect_to_route(organizations::teams::index, &organization);

    app.assert_model_missing(&assigned).await;

    Ok(())
}

#[laravel::test]
async fn only_organization_members_delete_a_team(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let team = Team::factory().create().await?;

    app.delete(format!("/teams/{}", team.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_model_exists(&team).await;

    Ok(())
}
