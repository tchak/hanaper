use app::http::handlers::sessions;
use app::models::{AccessGrant, AccessToken, Granted, Organization, Permission, Team, User};
use app::policies::granted;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn in_a_month() -> Timestamp {
    laravel::now().plus(30.days()).timestamp()
}

async fn token_for(user: &User) -> laravel::Result<String> {
    let grant = AccessGrant::factory().for_(AccessGrant::user, user).create().await?;

    AccessToken::issue(&grant, in_a_month()).await
}

#[laravel::test]
async fn a_token_acts_for_the_user_who_gave_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = token_for(&user).await?;

    app.get("/api/user")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("id", user.id.to_string());

    Ok(())
}

#[laravel::test]
async fn a_request_without_a_token_is_challenged(app: Application) -> laravel::Result<()> {
    app.get("/api/user")
        .await
        .assert_unauthorized()
        .assert_header("www-authenticate", "Bearer");

    Ok(())
}

#[laravel::test]
async fn a_token_that_is_not_one_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = token_for(&user).await?;

    for token in [
        "dn_unknown".to_owned(),
        token.trim_start_matches(AccessToken::PREFIX).to_owned(),
    ] {
        app.get("/api/user")
            .token(&token)
            .await
            .assert_unauthorized()
            .assert_header("www-authenticate", r#"Bearer error="invalid_token""#);
    }

    Ok(())
}

#[laravel::test]
async fn an_expired_token_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = token_for(&user).await?;

    app.travel(31.days());

    app.get("/api/user").token(&token).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn the_tokens_of_a_revoked_grant_are_refused(app: Application) -> laravel::Result<()> {
    let grant = AccessGrant::factory().create().await?;
    let token = AccessToken::issue(&grant, in_a_month()).await?;

    grant.delete().await?;

    app.get("/api/user").token(&token).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn using_a_token_tells_when_it_was_last_used(app: Application) -> laravel::Result<()> {
    let grant = AccessGrant::factory().create().await?;
    let token = AccessToken::issue(&grant, in_a_month()).await?;

    app.get("/api/user").token(&token).await.assert_ok();

    let stored = grant.tokens().first_or_fail().await?;
    assert!(stored.last_used_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_token_does_not_open_the_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = token_for(&user).await?;

    app.get("/profile")
        .token(&token)
        .await
        .assert_redirect_to_route(sessions::create, ());

    Ok(())
}

#[laravel::test]
async fn a_grant_permits_what_it_selects_up_to_its_permission(_app: Application) -> laravel::Result<()> {
    let selected = Organization::factory().create().await?;
    let other = Organization::factory().create().await?;
    let team = Team::factory().create().await?;
    let grant = AccessGrant::factory()
        .organizations(Permission::Read)
        .has(AccessGrant::organizations, &selected)
        .has(AccessGrant::teams, &team)
        .create()
        .await?;

    assert!(
        grant
            .permits(Granted::Organization(selected.id), Permission::Read)
            .await?
    );
    assert!(
        !grant
            .permits(Granted::Organization(selected.id), Permission::Write)
            .await?
    );
    assert!(!grant.permits(Granted::Organization(other.id), Permission::Read).await?);
    // Selected, but without a permission for teams.
    assert!(!grant.permits(Granted::Team(team.id), Permission::Read).await?);

    selected.delete().await?;

    assert_eq!(grant.organizations().query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_grant_to_all_organizations_permits_any(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let grant = AccessGrant::factory()
        .all_organizations(Permission::Write)
        .create()
        .await?;

    assert!(
        grant
            .permits(Granted::Organization(organization.id), Permission::Write)
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn without_a_grant_nothing_more_is_refused(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;

    assert!(granted(Granted::Organization(organization.id), Permission::Write).await?);

    Ok(())
}

#[laravel::test]
async fn with_a_grant_what_it_does_not_permit_is_refused(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let grant = AccessGrant::factory().organizations(Permission::Write).create().await?;

    laravel::context::add_hidden(AccessGrant::CONTEXT_KEY, grant.id);

    assert!(!granted(Granted::Organization(organization.id), Permission::Read).await?);

    Ok(())
}
