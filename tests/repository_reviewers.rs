use app::http::handlers::{repositories, teams};
use app::models::{Organization, Repository, RepositoryState, Team, TeamMembership, User};
use laravel::model::create;
use laravel::testing::prelude::*;

/// An organization and one of its members, who gets to manage its repositories and teams.
async fn organization_and_manager() -> laravel::Result<(Organization, User)> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;

    Ok((organization, manager))
}

/// A team of the organization with as many members as asked.
async fn team_of(organization: &Organization, members: usize) -> laravel::Result<Team> {
    let team = create!(Team::factory() { organization }).await?;

    for _ in 0..members {
        create!(TeamMembership::factory() { team: &team }).await?;
    }

    Ok(team)
}

fn manage(repository: &Repository) -> String {
    format!(
        "/organizations/{}/repositories/{}",
        repository.organization_id, repository.id
    )
}

fn assignment(repository: &Repository, team: &Team) -> String {
    format!("/repositories/{}/teams/{}", repository.id, team.id)
}

fn membership(membership: &TeamMembership) -> String {
    format!("/teams/{}/memberships/{}", membership.team_id, membership.id)
}

async fn only_membership(team: &Team) -> laravel::Result<TeamMembership> {
    team.memberships().first_or_fail().await
}

#[laravel::test]
async fn a_repository_is_published_once_a_team_with_a_member_reviews_it(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let mut repository = create!(Repository::factory().with_form() { organization: &organization }).await?;
    let publication = format!("{}/publication", manage(&repository));
    let confirmation = format!("{publication}/create");

    app.post(&publication).acting_as(&manager).await.assert_forbidden();

    // A team nobody belongs to reviews nothing.
    let team = team_of(&organization, 0).await?;
    repository.teams().attach(&team).await?;

    app.get(manage(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_reviewers", false);
    app.get(&confirmation)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_reviewers", false)
        .equals("can.publish", false);

    app.post(&publication).acting_as(&manager).await.assert_forbidden();

    // Past the policy, as a publication racing the removal of the last reviewer would be.
    assert!(repository.publish().await.is_err());
    assert_eq!(repository.fresh().await?.unwrap().state, RepositoryState::Draft);

    create!(TeamMembership::factory() { team: &team }).await?;

    app.get(&confirmation)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_reviewers", true)
        .equals("can.publish", true);

    let version = repository.publication().await?.version;

    app.post(format!("{publication}?version={version}"))
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(repository.fresh().await?.unwrap().state, RepositoryState::Published);

    Ok(())
}

#[laravel::test]
async fn a_draft_can_lose_its_teams_and_their_members(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    let staffed = team_of(&organization, 1).await?;
    let other = team_of(&organization, 1).await?;
    repository.teams().attach([&staffed, &other]).await?;

    app.get(format!("/repositories/{}/teams", repository.id))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("teams.0.can_remove", true)
        .equals("teams.1.can_remove", true);

    app.delete(membership(&only_membership(&staffed).await?))
        .acting_as(&manager)
        .await
        .assert_redirect_to(route!(teams::show, &staffed)?);

    for team in [&staffed, &other] {
        app.delete(assignment(&repository, team))
            .acting_as(&manager)
            .await
            .assert_redirect_to(route!(repositories::teams::index, &repository)?);
    }

    app.assert_database_count("repository_team", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_repository_past_the_draft_keeps_a_team_with_a_member(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;

    for repository in [
        create!(Repository::factory().published() { organization: &organization }).await?,
        create!(Repository::factory().closed() { organization: &organization }).await?,
    ] {
        let reviewers = repository.teams().query().first_or_fail().await?;
        let empty = team_of(&organization, 0).await?;
        repository.teams().attach(&empty).await?;

        app.delete(assignment(&repository, &reviewers))
            .acting_as(&manager)
            .await
            .assert_conflict();

        // A team without members isn't what the repository relies on.
        app.delete(assignment(&repository, &empty))
            .acting_as(&manager)
            .await
            .assert_redirect();

        let others = team_of(&organization, 1).await?;
        repository.teams().attach(&others).await?;

        app.get(format!("/repositories/{}/teams", repository.id))
            .acting_as(&manager)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("teams", 2)
            .equals("teams.0.can_remove", true)
            .equals("teams.1.can_remove", true);

        app.delete(assignment(&repository, &reviewers))
            .acting_as(&manager)
            .await
            .assert_redirect();

        app.get(format!("/repositories/{}/teams", repository.id))
            .acting_as(&manager)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("teams", 1)
            .equals("teams.0.can_remove", false);

        app.delete(assignment(&repository, &others))
            .acting_as(&manager)
            .await
            .assert_conflict();

        assert_eq!(repository.teams().query().count().await?, 1);
    }

    Ok(())
}

#[laravel::test]
async fn the_last_member_of_a_team_a_repository_relies_on_stays(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let reviewers = repository.teams().query().first_or_fail().await?;
    let last = only_membership(&reviewers).await?;
    let second = create!(TeamMembership::factory() { team: &reviewers }).await?;

    // With two members, either can go.
    app.get(format!("/teams/{}", reviewers.id))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("members", 2)
        .equals("must_keep_a_member", true);

    app.delete(membership(&second))
        .acting_as(&manager)
        .await
        .assert_redirect();

    app.delete(membership(&last))
        .acting_as(&manager)
        .await
        .assert_conflict();

    app.assert_model_exists(&last).await;

    // A team nobody belongs to takes nothing over.
    repository.teams().attach(&team_of(&organization, 0).await?).await?;

    app.get(format!("/teams/{}", reviewers.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("must_keep_a_member", true);

    // Another team with members takes over the reviews.
    let others = team_of(&organization, 1).await?;
    repository.teams().attach(&others).await?;

    app.get(format!("/teams/{}", reviewers.id))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("must_keep_a_member", false);

    app.delete(membership(&last))
        .acting_as(&manager)
        .await
        .assert_redirect();

    app.assert_model_missing(&last).await;

    // Which now makes that other team the one the repository relies on.
    app.delete(membership(&only_membership(&others).await?))
        .acting_as(&manager)
        .await
        .assert_conflict();

    Ok(())
}

#[laravel::test]
async fn a_draft_relies_on_no_team(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    let reviewers = team_of(&organization, 1).await?;
    repository.teams().attach(&reviewers).await?;

    app.get(format!("/teams/{}", reviewers.id))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("must_keep_a_member", false);

    app.delete(membership(&only_membership(&reviewers).await?))
        .acting_as(&manager)
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_team_a_repository_relies_on_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    let reviewers = repository.teams().query().first_or_fail().await?;

    app.delete(format!("/teams/{}", reviewers.id))
        .acting_as(&manager)
        .await
        .assert_forbidden();

    app.assert_model_exists(&reviewers).await;

    Ok(())
}
