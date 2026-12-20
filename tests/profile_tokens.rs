use app::mail::AccessTokenCreated;
use app::models::{self, AccessGrant, AccessToken, Organization, Permission, Repository, Team, User};
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::Value;

fn new_token(organizations: Value) -> Value {
    json!({
        "name": "Back office export",
        "current_password": "password",
        "lifetime": "month",
        "organizations": organizations,
        "teams": { "permission": null, "all": false, "ids": [] },
        "applications": { "permission": null, "all": false, "ids": [] },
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
        .json(new_token(
            json!({ "permission": "read", "all": false, "ids": [picked.id] }),
        ))
        .await;

    response.assert_ok();
    let token = response.json()["token"]
        .as_str()
        .expect("the token is answered")
        .to_owned();
    assert!(token.starts_with(AccessToken::PREFIX));

    let grant = AccessGrant::query().first_or_fail().await?;
    assert_eq!(grant.user_id, user.id);
    assert_eq!(grant.name, "Back office export");
    assert_eq!(grant.organization_permission, Some(Permission::Read));
    assert!(!grant.all_organizations);
    assert_eq!(grant.team_permission, None);
    assert!(
        grant
            .permits(models::Granted::Organization(picked.id), Permission::Read)
            .await?
    );
    assert!(
        !grant
            .permits(models::Granted::Organization(other.id), Permission::Read)
            .await?
    );

    let stored = grant.tokens().first_or_fail().await?;
    assert_eq!(
        stored.expires_at.as_second() / 86_400,
        laravel::now().plus(30.days()).timestamp().as_second() / 86_400,
    );

    mail.assert_queued_where::<AccessTokenCreated>(|queued| {
        queued.has_to(&user.email) && queued.html().is_some_and(|html| html.contains("Back office export"))
    });

    // The token is only ever shown here: the server keeps its hash.
    assert_ne!(stored.token_hash, token);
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
        .json(new_token(
            json!({ "permission": "write", "all": true, "ids": [organization.id] }),
        ))
        .await
        .assert_ok();

    let grant = AccessGrant::query().first_or_fail().await?;
    assert!(grant.all_organizations);
    assert_eq!(grant.organizations().query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_token_needs_the_password_and_access_to_something_picked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut wrong_password = new_token(json!({ "permission": "read", "all": true, "ids": [] }));
    wrong_password["current_password"] = json!("not the password");

    app.post("/profile/tokens")
        .acting_as(&user)
        .json(wrong_password)
        .await
        .assert_invalid(&["current_password"]);

    app.post("/profile/tokens")
        .acting_as(&user)
        .json(new_token(json!({ "permission": null, "all": false, "ids": [] })))
        .await
        .assert_invalid(&["organizations.permission"]);

    app.post("/profile/tokens")
        .acting_as(&user)
        .json(new_token(json!({ "permission": "read", "all": false, "ids": [] })))
        .await
        .assert_invalid(&["organizations.ids"]);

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

    let mut token = new_token(json!({ "permission": "read", "all": false, "ids": [theirs.id, not_theirs.id] }));
    token["teams"] = json!({ "permission": "read", "all": false, "ids": [team.id] });
    token["applications"] = json!({ "permission": "write", "all": false, "ids": [application.id] });

    app.post("/profile/tokens")
        .acting_as(&user)
        .json(token)
        .await
        .assert_invalid(&["organizations.ids", "teams.ids", "applications.ids"]);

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
        .json(new_token(json!({ "permission": "read", "all": true, "ids": [] })))
        .await
        .assert_conflict();

    Ok(())
}

#[laravel::test]
async fn users_see_their_own_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let organization = Organization::factory().with_member(&user).create().await?;
    let grant = AccessGrant::factory()
        .for_(AccessGrant::user, &user)
        .organizations(Permission::Read)
        .has(AccessGrant::organizations, &organization)
        .create()
        .await?;
    AccessToken::issue(&grant, laravel::now().plus(7.days()).timestamp()).await?;
    AccessGrant::factory().create().await?;

    app.get("/profile/tokens")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Tokens/Index")
        .has_count("tokens", 1)
        .equals("tokens.0.id", grant.id)
        .equals("tokens.0.organizations.permission", "read")
        .equals("tokens.0.organizations.picked.0", organization.name.as_str())
        .equals("tokens.0.teams.permission", Value::Null)
        .equals("tokens.0.last_used_at", Value::Null);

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
        .equals("applications.0.id", application.id);

    Ok(())
}

#[laravel::test]
async fn users_revoke_their_tokens_and_no_one_elses(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let grant = AccessGrant::factory().for_(AccessGrant::user, &user).create().await?;
    let token = AccessToken::issue(&grant, laravel::now().plus(7.days()).timestamp()).await?;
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
