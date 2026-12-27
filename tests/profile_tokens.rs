use app::mail::AccessTokenCreated;
use app::models::{self, AccessGrant, AccessToken, Granted, Organization, Permission, Reach, Repository, Team, User};
use laravel::mail;
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::confirmed;

fn no_access() -> Value {
    json!({ "permission": null, "reach": "picked", "ids": [], "repository_ids": [] })
}

fn picking(permission: &str, ids: &[Uuid]) -> Value {
    json!({ "permission": permission, "reach": "picked", "ids": ids, "repository_ids": [] })
}

fn picking_repositories(permission: &str, repository_ids: &[Uuid]) -> Value {
    json!({ "permission": permission, "reach": "repositories", "ids": [], "repository_ids": repository_ids })
}

fn managing(organization: Uuid) -> Granted {
    Granted::Organization {
        organization,
        repository: None,
    }
}

fn new_token(organizations: Value) -> Value {
    json!({
        "name": "Back office export",
        "lifetime": "month",
        "organizations": organizations,
        "teams": no_access(),
        "applications": no_access(),
    })
}

#[laravel::test]
async fn users_create_a_token_for_the_organizations_they_pick(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let picked = Organization::factory().with_member(&user).create().await?;
    let other = Organization::factory().with_member(&user).create().await?;

    let response = app
        .post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(new_token(picking("read", &[picked.id])))
        .await;

    response.assert_ok();
    let token = response.json()["token"]
        .as_str()
        .expect("the token is answered")
        .to_owned();
    assert!(token.starts_with(AccessToken::PREFIX));

    let grant = AccessGrant::query().first_or_fail().await?;
    assert_eq!(grant.user_id, user.id);
    assert_eq!(grant.organization_permission, Some(Permission::Read));
    assert_eq!(grant.organization_reach, Reach::Picked);
    assert_eq!(grant.team_permission, None);
    assert!(grant.permits(managing(picked.id), Permission::Read).await?);
    assert!(!grant.permits(managing(other.id), Permission::Read).await?);

    let stored = grant.token().first_or_fail().await?;
    assert_eq!(stored.name, "Back office export");
    assert_eq!(
        stored.expires_at.expect("the token expires").as_second() / 86_400,
        laravel::now().plus(30.days()).timestamp().as_second() / 86_400,
    );

    mail.assert_queued_where::<AccessTokenCreated>(|queued| {
        queued.has_to(&user.email) && queued.html().is_some_and(|html| html.contains("Back office export"))
    });

    app.get("/api/user").token(&token).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_token_for_all_ignores_what_is_picked(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(new_token(
            json!({ "permission": "write", "reach": "all", "ids": [organization.id], "repository_ids": [] }),
        ))
        .await
        .assert_ok();

    let grant = AccessGrant::query().first_or_fail().await?;
    assert_eq!(grant.organization_reach, Reach::All);
    assert_eq!(grant.organizations().query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_token_reaches_all_of_what_the_user_has_none_of_yet(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().create().await?;
    let mut token = new_token(no_access());
    token["teams"] = json!({ "permission": "read", "reach": "all", "ids": [], "repository_ids": [] });

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(token)
        .await
        .assert_ok();

    let grant = AccessGrant::query().first_or_fail().await?;
    assert_eq!(grant.team_permission, Some(Permission::Read));
    assert_eq!(grant.team_reach, Reach::All);

    Ok(())
}

#[laravel::test]
async fn a_token_that_reaches_all_of_a_kind_lasts_a_month_at_most(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    let mut token = new_token(picking("read", &[organization.id]));
    token["applications"] = json!({ "permission": "write", "reach": "all", "ids": [], "repository_ids": [] });
    token["lifetime"] = json!("quarter");

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(token)
        .await
        .assert_invalid(&["lifetime"]);

    // Picking keeps the longer lifetimes open.
    let mut token = new_token(picking("read", &[organization.id]));
    token["lifetime"] = json!("year");

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(token)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_token_needs_confirming_it_is_the_user_and_access_to_something_picked(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    // A token acts as its user: being signed in isn't enough to make one.
    app.post("/profile/tokens")
        .acting_as(&user)
        .json(new_token(picking("read", &[organization.id])))
        .await
        .assert_forbidden();

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(new_token(no_access()))
        .await
        .assert_invalid(&["organizations.permission"]);

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(new_token(picking("read", &[])))
        .await
        .assert_invalid(&["organizations.ids"]);

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(new_token(picking_repositories("read", &[])))
        .await
        .assert_invalid(&["organizations.repository_ids"]);

    app.assert_database_count("access_grants", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_token_only_reaches_what_is_the_users(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let theirs = Organization::factory().with_member(&user).create().await?;
    let not_theirs = Organization::factory().create().await?;
    let team = Team::factory().create().await?;
    let application = models::Application::start(
        &Repository::factory().published().create().await?,
        &User::factory().create().await?,
    )
    .await?;

    let mut token = new_token(picking("read", &[theirs.id, not_theirs.id]));
    token["teams"] = picking("read", &[team.id]);
    token["applications"] = picking("write", &[application.id]);

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(token)
        .await
        .assert_invalid(&["organizations.ids", "teams.ids", "applications.ids"]);

    app.assert_database_count("access_grants", 0).await;

    Ok(())
}

/// A repository of an organization the user belongs to, another assigned to one of their teams,
/// and a third they have an application on: one for each kind a token reaches repositories of.
async fn repositories_of(user: &User) -> laravel::Result<(Repository, Repository, Repository)> {
    let organization = Organization::factory().with_member(user).create().await?;
    let managed = create!(Repository::factory() { organization: &organization }).await?;

    let team = Team::factory().with_member(user).create().await?;
    let reviewed = create!(Repository::factory() { organization_id: team.organization_id }).await?;
    reviewed.assign(&team).await?;

    let applied = Repository::factory().published().create().await?;
    models::Application::start(&applied, user).await?;

    Ok((managed, reviewed, applied))
}

#[laravel::test]
async fn users_create_a_token_for_the_repositories_they_pick(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().create().await?;
    let (managed, reviewed, applied) = repositories_of(&user).await?;

    let mut token = new_token(picking_repositories("write", &[managed.id]));
    token["teams"] = picking_repositories("read", &[reviewed.id]);
    token["applications"] = picking_repositories("write", &[applied.id]);

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(token)
        .await
        .assert_ok();

    let grant = AccessGrant::query().first_or_fail().await?;
    assert_eq!(grant.organization_reach, Reach::Repositories);
    assert_eq!(grant.team_reach, Reach::Repositories);
    assert_eq!(grant.application_reach, Reach::Repositories);
    assert_eq!(ids(grant.managed_repositories().get().await?), [managed.id]);
    assert_eq!(ids(grant.reviewed_repositories().get().await?), [reviewed.id]);
    assert_eq!(ids(grant.applied_repositories().get().await?), [applied.id]);
    assert!(
        grant
            .permits(
                Granted::Application {
                    application: None,
                    repository: applied.id
                },
                Permission::Write
            )
            .await?
    );

    Ok(())
}

fn ids(repositories: Vec<Repository>) -> Vec<Uuid> {
    repositories.iter().map(|repository| repository.id).collect()
}

#[laravel::test]
async fn a_token_only_reaches_repositories_the_user_reaches_that_way(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (managed, reviewed, applied) = repositories_of(&user).await?;
    let elsewhere = Repository::factory().published().create().await?;

    // Each kind reaches its own repositories: one the user manages isn't one they review.
    let mut token = new_token(picking_repositories("read", &[elsewhere.id]));
    token["teams"] = picking_repositories("read", &[managed.id]);
    token["applications"] = picking_repositories("write", &[reviewed.id, applied.id]);

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(token)
        .await
        .assert_invalid(&[
            "organizations.repository_ids",
            "teams.repository_ids",
            "applications.repository_ids",
        ]);

    app.assert_database_count("access_grants", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_account_holds_so_many_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    AccessGrant::factory()
        .for_(AccessGrant::user, &user)
        .count(AccessGrant::MAX_PER_USER as usize)
        .create()
        .await?;

    app.post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(new_token(
            json!({ "permission": "read", "reach": "all", "ids": [], "repository_ids": [] }),
        ))
        .await
        .assert_conflict();

    Ok(())
}

#[laravel::test]
async fn users_see_their_own_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let mut grant = AccessGrant::factory()
        .for_(AccessGrant::user, &user)
        .organizations(Permission::Read)
        .has(AccessGrant::organizations, &organization)
        .create()
        .await?;
    AccessToken::issue(&mut grant, "Export", laravel::now().plus(7.days()).timestamp()).await?;
    AccessGrant::factory().create().await?;

    app.get("/profile/tokens")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Tokens/Index")
        .has_count("tokens", 1)
        .equals("tokens.0.id", grant.id)
        .equals("tokens.0.name", "Export")
        .equals("tokens.0.organizations.permission", "read")
        .equals("tokens.0.organizations.picked.0", organization.name.as_str())
        .equals("tokens.0.teams.permission", Value::Null)
        .equals("tokens.0.last_used_at", Value::Null);

    Ok(())
}

#[laravel::test]
async fn users_see_the_repositories_their_tokens_reach(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().create().await?;
    let mut grant = AccessGrant::factory()
        .for_(AccessGrant::user, &user)
        .managed_repositories(Permission::Write)
        .has(AccessGrant::managed_repositories, &repository)
        .create()
        .await?;
    AccessToken::issue(&mut grant, "Export", laravel::now().plus(7.days()).timestamp()).await?;

    app.get("/profile/tokens")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tokens.0.organizations.reach", "repositories")
        .has_count("tokens.0.organizations.picked", 1)
        .equals("tokens.0.organizations.picked.0", repository.name.as_str());

    Ok(())
}

#[laravel::test]
async fn the_form_lists_only_what_is_the_users(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let team = Team::factory().with_member(&user).create().await?;
    let application = models::Application::start(&Repository::factory().published().create().await?, &user).await?;
    Organization::factory().create().await?;
    Team::factory().create().await?;
    Repository::factory().published().create().await?;

    app.get("/profile/tokens/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Tokens/Create")
        .has_count("organizations", 1)
        .equals("organizations.0.id", organization.id)
        .has_count("teams", 1)
        .equals("teams.0.id", team.id)
        .has_count("applications", 1)
        .equals("applications.0.id", application.id)
        .has_count("repositories.organizations", 0)
        .has_count("repositories.teams", 0)
        .has_count("repositories.applications", 1)
        .equals(
            "repositories.applications.0.id",
            application.repository().first_or_fail().await?.id,
        );

    Ok(())
}

#[laravel::test]
async fn the_form_lists_the_repositories_the_user_reaches_each_way(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (managed, reviewed, applied) = repositories_of(&user).await?;

    app.get("/profile/tokens/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("repositories.organizations", 1)
        .equals("repositories.organizations.0.id", managed.id)
        .has_count("repositories.teams", 1)
        .equals("repositories.teams.0.id", reviewed.id)
        .has_count("repositories.applications", 1)
        .equals("repositories.applications.0.id", applied.id);

    Ok(())
}

#[laravel::test]
async fn users_revoke_their_tokens_and_no_one_elses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut grant = AccessGrant::factory().for_(AccessGrant::user, &user).create().await?;
    let token = AccessToken::issue(&mut grant, "Export", laravel::now().plus(7.days()).timestamp()).await?;
    let someone_elses = AccessGrant::factory().create().await?;

    app.delete(format!("/profile/tokens/{}", someone_elses.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.assert_model_exists(&someone_elses).await;

    app.delete(format!("/profile/tokens/{}", grant.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/profile/tokens");
    app.assert_model_missing(&grant).await;
    app.get("/api/user").token(&token).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn tokens_wait_for_a_confirmed_address(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/profile/tokens")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    Ok(())
}

#[laravel::test]
async fn a_token_that_cannot_be_told_of_is_not_kept(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    // Whose address no email can be sent to, which is only found out once the token is made.
    let user = create!(User::factory() { email: "not an address" }).await?;
    let organization = Organization::factory().with_member(&user).create().await?;

    let response = app
        .post("/profile/tokens")
        .acting_as(&user)
        .with_session(confirmed())
        .json(new_token(picking("read", &[organization.id])))
        .await;

    assert!(response.json().get("token").is_none());
    assert!(!response.status().is_success());

    // Nobody was shown the token, so nothing is left of it.
    app.assert_database_count("access_grants", 0).await;
    app.assert_database_count("personal_access_tokens", 0).await;

    Ok(())
}
