use app::http::handlers::{applications, organizations, repositories, sessions, teams};
use app::models::{Organization, Repository, Team, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_signin_page_renders(app: Application) {
    app.get("/signin")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Sessions/Create");
}

#[laravel::test]
async fn users_can_sign_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com", password: "correct horse" }).await?;

    app.post("/signin")
        .form([("email", "Taylor@Example.com"), ("password", "correct horse")])
        .await
        .assert_redirect_to(route!(applications::index)?)
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn users_cannot_sign_in_with_a_wrong_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "correct horse" }).await?;

    app.post("/signin")
        .form([("email", user.email.as_str()), ("password", "wrong horse")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_failed_signins_are_throttled(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "correct horse" }).await?;

    for _ in 0..5 {
        app.post("/signin")
            .form([("email", user.email.as_str()), ("password", "wrong horse")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/signin")
        .form([("email", user.email.as_str()), ("password", "correct horse")])
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_can_sign_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/signout")
        .acting_as(&user)
        .await
        .assert_redirect_to(route!(sessions::create)?)
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn members_of_an_organization_start_on_their_organizations(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com", password: "correct horse" }).await?;
    Organization::factory().with_member(&user).create().await?;
    // Having a repository as well doesn't change where they start.
    let team = Team::factory().with_member(&user).create().await?;
    let repository = create!(Repository::factory() { organization_id: team.organization_id }).await?;
    repository.teams().attach(&team).await?;

    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .await
        .assert_redirect_to(route!(organizations::index)?);

    Ok(())
}

#[laravel::test]
async fn users_with_a_repository_and_no_organization_start_on_their_repositories(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com", password: "correct horse" }).await?;
    let team = Team::factory().with_member(&user).create().await?;
    let repository = create!(Repository::factory() { organization_id: team.organization_id }).await?;
    repository.teams().attach(&team).await?;

    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .await
        .assert_redirect_to(route!(repositories::index)?);

    Ok(())
}

#[laravel::test]
async fn users_with_neither_start_on_their_applications(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com", password: "correct horse" }).await?;
    // A team with no repository assigned doesn't count.
    Team::factory().with_member(&user).create().await?;

    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .await
        .assert_redirect_to(route!(applications::index)?);

    Ok(())
}

#[laravel::test]
async fn the_page_a_user_was_after_wins_over_their_teams(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com", password: "correct horse" }).await?;
    let team = Team::factory().with_member(&user).create().await?;
    let page = route!(teams::show, &team)?;

    let guest = app.get(&page).await;
    guest.assert_redirect_to(route!(sessions::create)?);

    app.post("/signin")
        .with_cookies_from(&guest)
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .await
        .assert_redirect_to(&page);

    Ok(())
}
