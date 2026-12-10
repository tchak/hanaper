use app::http::handlers::organizations;
use app::models::{Organization, Repository, Team, User};
use laravel::model::create;
use laravel::testing::prelude::*;

struct Fixture {
    manager: User,
    organization: Organization,
    repository: Repository,
}

/// A repository in an organization that `manager` belongs to.
async fn fixture() -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;

    Ok(Fixture {
        manager,
        organization,
        repository,
    })
}

/// Where the organization's members manage the repository.
fn manage(repository: &Repository) -> String {
    format!(
        "/organizations/{}/repositories/{}",
        repository.organization_id, repository.id
    )
}

fn teams(repository: &Repository) -> String {
    format!("{}/teams", manage(repository))
}

async fn assigned(repository: &Repository) -> laravel::Result<usize> {
    Ok(repository.teams().query().count().await? as usize)
}

#[laravel::test]
async fn organization_members_assign_teams_to_a_repository(app: Application) -> laravel::Result<()> {
    let Fixture {
        manager,
        organization,
        repository,
    } = fixture().await?;
    let rockets = create!(Team::factory() { organization: &organization, name: "Rockets" }).await?;
    let anvils = create!(Team::factory() { organization: &organization, name: "Anvils" }).await?;

    app.post(teams(&repository))
        .acting_as(&manager)
        .form([("team_id", rockets.id.to_string())])
        .from(&manage(&repository))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organizations/Repositories/Show")
        .has_count("teams", 1)
        .equals("teams.0.name", "Rockets")
        .has_count("available_teams", 1)
        .flash("notice", "team_assigned");

    app.post(teams(&repository))
        .acting_as(&manager)
        .form([("team_id", anvils.id.to_string())])
        .await
        .assert_redirect();

    assert_eq!(assigned(&repository).await?, 2);

    Ok(())
}

#[laravel::test]
async fn a_team_is_assigned_only_once(app: Application) -> laravel::Result<()> {
    let Fixture {
        manager,
        organization,
        repository,
    } = fixture().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;
    repository.teams().attach(&team).await?;

    app.post(teams(&repository))
        .acting_as(&manager)
        .form([("team_id", team.id.to_string())])
        .await
        .assert_invalid(&["team_id"]);

    assert_eq!(assigned(&repository).await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_teams_of_the_repository_organization_can_be_assigned(app: Application) -> laravel::Result<()> {
    let Fixture {
        manager, repository, ..
    } = fixture().await?;
    // The manager runs this other organization too, which still doesn't let its teams in.
    let elsewhere = Organization::factory().with_member(&manager).create().await?;
    let outsiders = create!(Team::factory() { organization: &elsewhere }).await?;

    app.post(teams(&repository))
        .acting_as(&manager)
        .form([("team_id", outsiders.id.to_string())])
        .await
        .assert_invalid(&["team_id"]);

    app.post(teams(&repository))
        .acting_as(&manager)
        .form([("team_id", "not a team")])
        .await
        .assert_invalid(&["team_id"]);

    app.post(teams(&repository))
        .acting_as(&manager)
        .form([("team_id", "")])
        .await
        .assert_invalid(&["team_id"]);

    assert_eq!(assigned(&repository).await?, 0);

    Ok(())
}

#[laravel::test]
async fn organization_members_remove_teams_from_a_repository(app: Application) -> laravel::Result<()> {
    let Fixture {
        manager,
        organization,
        repository,
    } = fixture().await?;
    let member = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&member) { organization: &organization }).await?;
    repository.teams().attach(&team).await?;

    let path = format!("/repositories/{}", repository.id);

    app.get(&path).acting_as(&member).await.assert_ok();

    app.delete(format!("{}/{}", teams(&repository), team.id))
        .acting_as(&manager)
        .await
        .assert_redirect_to(route!(organizations::repositories::show, &organization, &repository)?);

    assert_eq!(assigned(&repository).await?, 0);
    app.assert_model_exists(&team).await;

    // The team was the member's only way in.
    app.get(&path).acting_as(&member).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_team_that_is_not_assigned_cannot_be_removed(app: Application) -> laravel::Result<()> {
    let Fixture {
        manager,
        organization,
        repository,
    } = fixture().await?;
    let team = create!(Team::factory() { organization: &organization }).await?;

    app.delete(format!("{}/{}", teams(&repository), team.id))
        .acting_as(&manager)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn team_members_and_strangers_cannot_change_the_teams(app: Application) -> laravel::Result<()> {
    let Fixture {
        organization,
        repository,
        ..
    } = fixture().await?;
    let member = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let team = create!(Team::factory().with_member(&member) { organization: &organization }).await?;
    let other = create!(Team::factory() { organization: &organization }).await?;
    repository.teams().attach(&team).await?;

    app.post(teams(&repository))
        .acting_as(&member)
        .form([("team_id", other.id.to_string())])
        .await
        .assert_not_found();
    app.delete(format!("{}/{}", teams(&repository), team.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    app.post(teams(&repository))
        .acting_as(&stranger)
        .form([("team_id", other.id.to_string())])
        .await
        .assert_not_found();
    app.delete(format!("{}/{}", teams(&repository), team.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    assert_eq!(assigned(&repository).await?, 1);

    Ok(())
}
