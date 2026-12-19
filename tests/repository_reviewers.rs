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
    format!("/repositories/{}", repository.id)
}

fn assignment(repository: &Repository, team: &Team) -> String {
    format!("/repositories/{}/teams/{}", repository.id, team.id)
}

fn teams_of(repository: &Repository) -> String {
    format!("/repositories/{}/teams", repository.id)
}

fn default_team(repository: &Repository) -> String {
    format!("/repositories/{}/default-team", repository.id)
}

fn membership(membership: &TeamMembership) -> String {
    format!("/teams/{}/memberships/{}", membership.team_id, membership.id)
}

async fn only_membership(team: &Team) -> laravel::Result<TeamMembership> {
    team.memberships().first_or_fail().await
}

#[laravel::test]
async fn a_repository_is_published_once_its_default_team_has_a_member(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form() { organization: &organization }).await?;
    let publication = format!("{}/publication", manage(&repository));
    let confirmation = format!("{publication}/create");

    let version = repository.publication().await?.version;
    let confirmed = format!("{publication}?version={version}");

    app.post(&confirmed).acting_as(&manager).await.assert_conflict();

    // A team nobody belongs to reviews nothing.
    let team = team_of(&organization, 0).await?;
    repository.assign(&team).await?;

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

    app.post(&confirmed).acting_as(&manager).await.assert_conflict();

    assert_eq!(repository.fresh().await?.unwrap().state, RepositoryState::Draft);

    create!(TeamMembership::factory() { team: &team }).await?;

    app.get(&confirmation)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_reviewers", true)
        .equals("can.publish", true);

    app.post(&confirmed).acting_as(&manager).await.assert_redirect();

    assert_eq!(repository.fresh().await?.unwrap().state, RepositoryState::Published);

    Ok(())
}

#[laravel::test]
async fn the_members_of_another_team_do_not_publish_a_repository(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().with_form() { organization: &organization }).await?;
    let empty = team_of(&organization, 0).await?;
    let others = team_of(&organization, 1).await?;
    repository.assign(&empty).await?;
    repository.assign(&others).await?;

    app.get(format!("{}/publication/create", manage(&repository)))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_reviewers", false)
        .equals("can.publish", false);

    repository.make_default(&others).await?;

    app.get(format!("{}/publication/create", manage(&repository)))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_reviewers", true)
        .equals("can.publish", true);

    Ok(())
}

#[laravel::test]
async fn a_draft_keeps_only_its_default_team(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory() { organization: &organization }).await?;
    let default = team_of(&organization, 1).await?;
    let other = team_of(&organization, 1).await?;
    let empty = team_of(&organization, 0).await?;
    repository.assign(&default).await?;
    repository.assign(&other).await?;
    repository.assign(&empty).await?;

    app.get(teams_of(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("teams.0.is_default", true)
        .equals("teams.0.can_remove", false)
        .equals("teams.1.can_remove", true)
        .equals("teams.2.can_remove", true)
        // A draft can make a team nobody belongs to its default one.
        .equals("teams.1.can_make_default", true)
        .equals("teams.2.can_make_default", true);

    // Its default team's members can all leave.
    app.delete(membership(&only_membership(&default).await?))
        .acting_as(&manager)
        .await
        .assert_redirect_to_route(teams::show, &default);

    for team in [&other, &empty] {
        app.delete(assignment(&repository, team))
            .acting_as(&manager)
            .await
            .assert_redirect_to_route(repositories::teams::index, &repository);
    }

    app.delete(assignment(&repository, &default))
        .acting_as(&manager)
        .await
        .assert_conflict();

    app.assert_database_count("repository_team", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_repository_past_the_draft_keeps_a_default_team_with_a_member(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;

    for repository in [
        create!(Repository::factory().published() { organization: &organization }).await?,
        create!(Repository::factory().closed() { organization: &organization }).await?,
    ] {
        let reviewers = repository.teams().query().first_or_fail().await?;
        let empty = team_of(&organization, 0).await?;
        let others = team_of(&organization, 1).await?;
        repository.assign(&empty).await?;
        repository.assign(&others).await?;

        app.get(teams_of(&repository))
            .acting_as(&manager)
            .await
            .assert_ok()
            .assert_inertia()
            .has_count("teams", 3)
            .equals("teams.0.id", reviewers.id)
            .equals("teams.0.can_remove", false)
            .equals("teams.1.can_remove", true)
            .equals("teams.2.can_remove", true);

        // A team nobody belongs to can't review the applications.
        app.put(default_team(&repository))
            .acting_as(&manager)
            .form([("team_id", empty.id.to_string())])
            .await
            .assert_conflict();

        app.put(default_team(&repository))
            .acting_as(&manager)
            .form([("team_id", others.id.to_string())])
            .await
            .assert_redirect();

        // The former default team can go now.
        app.delete(assignment(&repository, &reviewers))
            .acting_as(&manager)
            .await
            .assert_redirect();

        app.delete(assignment(&repository, &others))
            .acting_as(&manager)
            .await
            .assert_conflict();

        let repository = repository.fresh().await?.unwrap();

        assert_eq!(repository.default_team_id, Some(others.id));
        assert_eq!(repository.teams().query().count().await?, 2);
    }

    Ok(())
}

#[laravel::test]
async fn a_team_without_members_is_not_offered_as_the_default(app: Application) -> laravel::Result<()> {
    let (organization, manager) = organization_and_manager().await?;
    let repository = create!(Repository::factory().published() { organization: &organization }).await?;
    // Named, because the page lists teams by name.
    let empty = create!(Team::factory() { organization: &organization, name: "Anvils" }).await?;
    let staffed = create!(Team::factory() { organization: &organization, name: "Rockets" }).await?;
    create!(TeamMembership::factory() { team: &staffed }).await?;
    repository.assign(&empty).await?;
    repository.assign(&staffed).await?;

    app.get(teams_of(&repository))
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("teams", 3)
        .equals("teams.0.can_make_default", false)
        .equals("teams.1.members_count", 0)
        .equals("teams.1.can_make_default", false)
        .equals("teams.2.members_count", 1)
        .equals("teams.2.can_make_default", true);

    Ok(())
}

#[laravel::test]
async fn the_last_member_of_a_default_team_stays(app: Application) -> laravel::Result<()> {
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

    // Nor can they leave.
    app.delete(membership(&last))
        .acting_as(&User::find_or_fail(last.user_id).await?)
        .await
        .assert_conflict();

    app.assert_model_exists(&last).await;

    // Another team with members takes nothing over until it is made the default one.
    let others = team_of(&organization, 1).await?;
    repository.assign(&others).await?;

    app.get(format!("/teams/{}", reviewers.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("must_keep_a_member", true);
    app.get(format!("/teams/{}", others.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("must_keep_a_member", false);

    repository.make_default(&others).await?;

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
    repository.assign(&reviewers).await?;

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
