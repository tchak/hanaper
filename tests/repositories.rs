use app::http::handlers::{organizations, repositories};
use app::models::{Organization, Repository, Team, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn users_see_the_repositories_assigned_to_their_teams(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let acme = create!(Organization::factory().with_member(&user) { name: "Acme" }).await?;
    let rockets = create!(Team::factory().with_member(&user) { organization: &acme }).await?;
    let anvils = create!(Team::factory().with_member(&user) { organization: &acme }).await?;
    let magnets = create!(Team::factory() { organization: &acme }).await?;

    let engine = create!(Repository::factory() { organization: &acme, name: "engine" }).await?;
    let catalogue =
        create!(Repository::factory() { organization: &acme, name: "catalogue", description: "Everything we sell." })
            .await?;
    let secret = create!(Repository::factory() { organization: &acme, name: "secret" }).await?;
    // Managing a repository's organization isn't being part of one of its teams.
    create!(Repository::factory() { organization: &acme, name: "unassigned" }).await?;

    // Reaching a repository through two teams lists it once.
    engine.teams().attach([&rockets, &anvils]).await?;
    catalogue.teams().attach(&anvils).await?;
    secret.teams().attach(&magnets).await?;

    app.get("/repositories")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Index")
        .has_count("repositories", 2)
        .equals("repositories.0.name", "catalogue")
        .equals("repositories.0.description", "Everything we sell.")
        .equals("repositories.0.organization", "Acme")
        .equals("repositories.1.name", "engine");

    Ok(())
}

#[laravel::test]
async fn organization_members_create_repositories(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let path = format!("/organizations/{}/repositories", organization.id);

    app.get(format!("{path}/create"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Create")
        .equals("organization.id", organization.id);

    let response = app
        .post(&path)
        .acting_as(&user)
        .form([("name", "engine"), ("description", "Goes up.")])
        .await;

    let repository = Repository::first_where(Repository::name.eq("engine"))
        .await?
        .expect("the repository is created");

    response.assert_redirect_to(route!(repositories::show, &repository)?);

    assert_eq!(repository.organization_id, organization.id);
    assert_eq!(repository.description.as_deref(), Some("Goes up."));

    app.post(&path)
        .acting_as(&user)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    app.assert_database_count("repositories", 1).await;

    Ok(())
}

#[laravel::test]
async fn only_organization_members_create_repositories(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    create!(Team::factory().with_member(&stranger) { organization: &organization }).await?;

    let path = format!("/organizations/{}/repositories", organization.id);

    app.get(format!("{path}/create"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(&path)
        .acting_as(&stranger)
        .form([("name", "engine")])
        .await
        .assert_not_found();

    app.assert_database_count("repositories", 0).await;

    Ok(())
}

#[laravel::test]
async fn organization_members_see_a_repository_and_can_manage_it(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = create!(Organization::factory().with_member(&manager) { name: "Acme" }).await?;
    let rockets = create!(Team::factory() { organization: &organization, name: "Rockets" }).await?;
    let anvils = create!(Team::factory() { organization: &organization, name: "Anvils" }).await?;
    Team::factory().create().await?;

    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    repository.teams().attach(&rockets).await?;

    app.get(format!("/repositories/{}", repository.id))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Show")
        .equals("repository.name", "engine")
        .equals("organization.name", "Acme")
        .equals("can.update", true)
        .has_count("teams", 1)
        .equals("teams.0.name", "Rockets")
        .equals("teams.0.can_view", true)
        // Only the organization's other teams can still be assigned.
        .has_count("available_teams", 1)
        .equals("available_teams.0.id", anvils.id)
        .equals("available_teams.0.name", "Anvils");

    Ok(())
}

#[laravel::test]
async fn team_members_see_a_repository_but_cannot_manage_it(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    let rockets =
        create!(Team::factory().with_member(&member) { organization: &organization, name: "Rockets" }).await?;
    let anvils = create!(Team::factory() { organization: &organization, name: "Anvils" }).await?;
    create!(Team::factory() { organization: &organization }).await?;

    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    repository.teams().attach([&rockets, &anvils]).await?;

    let path = format!("/repositories/{}", repository.id);

    app.get(&path)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Show")
        .equals("can.update", false)
        .has_count("teams", 2)
        .equals("teams.0.name", "Anvils")
        .equals("teams.0.can_view", false)
        .equals("teams.1.name", "Rockets")
        .equals("teams.1.can_view", true)
        .has_count("available_teams", 0);

    app.get(format!("{path}/edit"))
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.patch(&path)
        .acting_as(&member)
        .form([("name", "motor")])
        .await
        .assert_forbidden();
    app.delete(&path).acting_as(&member).await.assert_forbidden();

    app.assert_database_has("repositories", json!({ "id": repository.id, "name": "engine" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn others_cannot_see_or_change_a_repository(app: Application) -> laravel::Result<()> {
    let stranger = User::factory().create().await?;
    let organization = Organization::factory().create().await?;
    // A team of the organization that the repository isn't assigned to.
    create!(Team::factory().with_member(&stranger) { organization: &organization }).await?;

    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    let path = format!("/repositories/{}", repository.id);

    app.get(&path).acting_as(&stranger).await.assert_not_found();
    app.get(format!("{path}/edit"))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.patch(&path)
        .acting_as(&stranger)
        .form([("name", "motor")])
        .await
        .assert_not_found();
    app.delete(&path).acting_as(&stranger).await.assert_not_found();

    app.assert_database_has("repositories", json!({ "id": repository.id, "name": "engine" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn organization_members_can_rename_and_describe_a_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let repository = create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    let path = format!("/repositories/{}", repository.id);

    app.get(format!("{path}/edit"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Edit")
        .equals("repository.name", "engine");

    app.patch(&path)
        .acting_as(&user)
        .form([("name", "motor"), ("description", "Goes round.")])
        .await
        .assert_redirect_to(route!(repositories::show, &repository)?);

    app.assert_database_has(
        "repositories",
        json!({ "id": repository.id, "name": "motor", "description": "Goes round." }),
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
async fn organization_members_can_delete_a_repository(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    repository.teams().attach(&team).await?;

    app.delete(format!("/repositories/{}", repository.id))
        .acting_as(&user)
        .await
        .assert_redirect_to(route!(organizations::show, &organization)?);

    app.assert_model_missing(&repository).await;
    app.assert_database_count("repository_team", 0).await;
    app.assert_model_exists(&team).await;

    Ok(())
}

#[laravel::test]
async fn an_organization_page_lists_its_repositories(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    create!(Repository::factory() { organization: &organization, name: "engine" }).await?;
    create!(Repository::factory() { organization: &organization, name: "catalogue" }).await?;
    Repository::factory().create().await?;

    app.get(format!("/organizations/{}", organization.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("repositories", 2)
        .equals("repositories.0.name", "catalogue")
        .equals("repositories.1.name", "engine");

    Ok(())
}
