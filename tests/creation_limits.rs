use app::models::{Organization, OrganizationMembership, Repository, RepositoryPath, RepositoryPathState, Team, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn fixture() -> laravel::Result<(User, Organization)> {
    let manager = User::factory().creator().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((manager, organization))
}

#[laravel::test]
async fn users_create_only_so_many_organizations(app: Application) -> laravel::Result<()> {
    let (user, _) = fixture().await?;
    let create = || app.post("/organizations").acting_as(&user).form([("name", "Acme")]);

    for _ in 1..Organization::MAX_PER_CREATOR {
        create!(Organization::factory() { created_by_id: user.id }).await?;
    }

    // The one somebody else made them a member of doesn't count, and one they left does.
    create().await.assert_valid(&["name"]);
    OrganizationMembership::query()
        .filter(OrganizationMembership::user_id.eq(user.id))
        .delete()
        .await?;
    create().await.assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn an_organization_has_only_so_many_teams(app: Application) -> laravel::Result<()> {
    let (manager, organization) = fixture().await?;
    let create = || {
        app.post(format!("/organizations/{}/teams", organization.id))
            .acting_as(&manager)
            .form([("name", "Reviewers")])
    };

    Team::factory()
        .for_(Team::organization, &organization)
        .count(Team::MAX_PER_ORGANIZATION as usize - 1)
        .create()
        .await?;

    create().await.assert_valid(&["name"]);
    create().await.assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn an_organization_has_only_so_many_repositories(app: Application) -> laravel::Result<()> {
    let (manager, organization) = fixture().await?;
    let create = |path: &str| {
        app.post(format!("/organizations/{}/repositories", organization.id))
            .acting_as(&manager)
            .form([("name", "Grants"), ("path", path)])
    };

    Repository::factory()
        .for_(Repository::organization, &organization)
        .count(Repository::MAX_PER_ORGANIZATION as usize - 1)
        .create()
        .await?;

    create("last").await.assert_valid(&["name"]);
    create("one-too-many").await.assert_invalid(&["name"]);

    assert!(RepositoryPath::is_available("one-too-many", organization.id, None).await?);

    Ok(())
}

#[laravel::test]
async fn a_repository_has_only_so_many_paths(app: Application) -> laravel::Result<()> {
    let (manager, organization) = fixture().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let add = |path: &str| {
        app.post(format!("/repositories/{}/paths", repository.id))
            .acting_as(&manager)
            .form([("path", path)])
    };

    for number in repository.paths().count().await? + 1..RepositoryPath::MAX_PER_REPOSITORY {
        repository.add_path(&format!("path-{number}")).await?;
    }

    add("last").await.assert_valid(&["path"]);
    add("one-too-many").await.assert_invalid(&["path"]);

    let alternative = repository
        .paths()
        .filter(RepositoryPath::state.eq(RepositoryPathState::Active))
        .first_or_fail()
        .await?;
    repository.release(&alternative).await?;

    add("one-more").await.assert_valid(&["path"]);

    Ok(())
}

#[laravel::test]
async fn creations_are_throttled_together(app: Application) -> laravel::Result<()> {
    let (manager, organization) = fixture().await?;
    let create = |resource: &str| {
        app.post(format!("/organizations/{}/{resource}", organization.id))
            .acting_as(&manager)
            .form([("name", "Grants"), ("path", "grants")])
    };

    for _ in 0..20 {
        create("teams").await.assert_redirect();
    }

    create("teams").await.assert_too_many_requests();
    create("repositories").await.assert_too_many_requests();
    app.post("/organizations")
        .acting_as(&manager)
        .form([("name", "Acme")])
        .await
        .assert_too_many_requests();

    Ok(())
}
