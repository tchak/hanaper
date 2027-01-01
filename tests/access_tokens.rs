use app::http::handlers::sessions;
use app::models::{
    AccessGrant, AccessToken, Application as Submission, Granted, Organization, Permission, Repository, Team, User,
};
use app::policies::granted;
use laravel::auth::PersonalAccessToken;
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn in_a_month() -> Timestamp {
    laravel::now().plus(30.days()).timestamp()
}

/// Managing the organization itself, rather than one of its repositories.
fn managing(organization: Uuid) -> Granted {
    Granted::Organization {
        organization,
        repository: None,
    }
}

async fn token_for(user: &User) -> laravel::Result<String> {
    let mut grant = AccessGrant::factory().for_(AccessGrant::user, user).create().await?;

    AccessToken::issue(&mut grant, "Script", in_a_month()).await
}

#[laravel::test]
async fn a_token_acts_for_the_user_who_gave_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().administrator().create().await?;
    let token = token_for(&user).await?;

    app.get("/api/user")
        .token(&token)
        .await
        .assert_ok()
        .assert_json_path("id", user.id.to_string())
        // Nor does it tell whoever got hold of it which accounts are worth more than others.
        .assert_json_missing_path("administrator_since");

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
        "hnp_unknown".to_owned(),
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
async fn a_revoked_token_is_refused(app: Application) -> laravel::Result<()> {
    let mut grant = AccessGrant::factory().create().await?;
    let token = AccessToken::issue(&mut grant, "Script", in_a_month()).await?;

    grant.revoke().await?;

    app.get("/api/user").token(&token).await.assert_unauthorized();
    app.assert_model_missing(&grant).await;

    Ok(())
}

#[laravel::test]
async fn a_token_without_a_grant_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let token = PersonalAccessToken::create(&user, "Made without a grant").await?;

    app.get("/api/user")
        .token(token.plain_text())
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_token_has_the_scopes_its_grant_permits(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mut grant = AccessGrant::factory()
        .for_(AccessGrant::user, &user)
        .organizations(Permission::Write)
        .applications(Permission::Read)
        .create()
        .await?;
    AccessToken::issue(&mut grant, "Script", in_a_month()).await?;

    let tokens = PersonalAccessToken::of(&user).await?;

    assert_eq!(
        tokens[0].scopes,
        ["organizations:read", "organizations:write", "applications:read"]
            .into_iter()
            .collect(),
    );

    Ok(())
}

#[laravel::test]
async fn using_a_token_tells_when_it_was_last_used(app: Application) -> laravel::Result<()> {
    let mut grant = AccessGrant::factory().create().await?;
    let token = AccessToken::issue(&mut grant, "Script", in_a_month()).await?;

    app.get("/api/user").token(&token).await.assert_ok();

    let stored = grant.token().first_or_fail().await?;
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

    assert!(grant.permits(managing(selected.id), Permission::Read).await?);
    assert!(!grant.permits(managing(selected.id), Permission::Write).await?);
    assert!(!grant.permits(managing(other.id), Permission::Read).await?);
    // Selected, but without a permission for teams.
    assert!(
        !grant
            .permits(
                Granted::Team {
                    team: team.id,
                    repository: None
                },
                Permission::Read
            )
            .await?
    );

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

    assert!(grant.permits(managing(organization.id), Permission::Write).await?);

    Ok(())
}

#[laravel::test]
async fn without_a_grant_nothing_more_is_refused(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;

    assert!(granted(managing(organization.id), Permission::Write).await?);

    Ok(())
}

#[laravel::test]
async fn with_a_grant_what_it_does_not_permit_is_refused(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let grant = AccessGrant::factory().organizations(Permission::Write).create().await?;

    laravel::context::add_hidden(AccessGrant::CONTEXT_KEY, grant.id);

    assert!(!granted(managing(organization.id), Permission::Read).await?);

    Ok(())
}

#[laravel::test]
async fn a_grant_revoked_since_permits_nothing(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let grant = AccessGrant::factory()
        .all_organizations(Permission::Write)
        .create()
        .await?;

    laravel::context::add_hidden(AccessGrant::CONTEXT_KEY, grant.id);
    grant.delete().await?;

    assert!(!granted(managing(organization.id), Permission::Read).await?);

    Ok(())
}

#[laravel::test]
async fn a_grant_to_some_repositories_manages_only_them(_app: Application) -> laravel::Result<()> {
    let organization = Organization::factory().create().await?;
    let picked = create!(Repository::factory() { organization: &organization }).await?;
    let other = create!(Repository::factory() { organization: &organization }).await?;
    let team = Team::factory().create().await?;
    let grant = AccessGrant::factory()
        .managed_repositories(Permission::Write)
        .reviewed_repositories(Permission::Write)
        .has(AccessGrant::managed_repositories, &picked)
        .create()
        .await?;
    let managing_one = |repository: &Repository| Granted::Organization {
        organization: organization.id,
        repository: Some(repository.id),
    };

    assert!(grant.permits(managing_one(&picked), Permission::Write).await?);
    assert!(!grant.permits(managing_one(&other), Permission::Read).await?);
    // The organization itself is more than the repositories it picked.
    assert!(!grant.permits(managing(organization.id), Permission::Read).await?);
    // Picked to be managed, not reviewed.
    assert!(
        !grant
            .permits(
                Granted::Team {
                    team: team.id,
                    repository: Some(picked.id)
                },
                Permission::Read
            )
            .await?
    );

    picked.delete_and_release_paths().await?;

    assert_eq!(grant.managed_repositories().query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_grant_to_some_repositories_reviews_only_them(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let picked = Repository::factory().create().await?;
    let other = Repository::factory().create().await?;
    let grant = AccessGrant::factory()
        .reviewed_repositories(Permission::Read)
        .has(AccessGrant::reviewed_repositories, &picked)
        .create()
        .await?;
    let reviewing = |repository: Option<Uuid>| Granted::Team {
        team: team.id,
        repository,
    };

    assert!(grant.permits(reviewing(Some(picked.id)), Permission::Read).await?);
    assert!(!grant.permits(reviewing(Some(picked.id)), Permission::Write).await?);
    assert!(!grant.permits(reviewing(Some(other.id)), Permission::Read).await?);
    assert!(!grant.permits(reviewing(None), Permission::Read).await?);

    Ok(())
}

#[laravel::test]
async fn a_grant_to_some_repositories_applies_to_them_with_any_application(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let picked = Repository::factory().published().create().await?;
    let other = Repository::factory().published().create().await?;
    let grant = AccessGrant::factory()
        .for_(AccessGrant::user, &user)
        .applied_repositories(Permission::Write)
        .has(AccessGrant::applied_repositories, &picked)
        .create()
        .await?;
    let started_since = Submission::start(&picked, &user).await?;
    let applying = |application: Option<Uuid>, repository: &Repository| Granted::Application {
        application,
        repository: repository.id,
    };

    assert!(
        grant
            .permits(applying(Some(started_since.id), &picked), Permission::Write)
            .await?
    );
    assert!(grant.permits(applying(None, &picked), Permission::Write).await?);
    assert!(!grant.permits(applying(None, &other), Permission::Write).await?);

    Ok(())
}

#[laravel::test]
async fn a_grant_to_some_applications_starts_none(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let repository = Repository::factory().published().create().await?;
    let application = Submission::start(&repository, &user).await?;
    let grant = AccessGrant::factory()
        .for_(AccessGrant::user, &user)
        .applications(Permission::Write)
        .has(AccessGrant::applications, &application)
        .create()
        .await?;

    assert!(
        grant
            .permits(
                Granted::Application {
                    application: Some(application.id),
                    repository: repository.id
                },
                Permission::Write
            )
            .await?
    );
    assert!(
        !grant
            .permits(
                Granted::Application {
                    application: None,
                    repository: repository.id
                },
                Permission::Write
            )
            .await?
    );

    Ok(())
}
