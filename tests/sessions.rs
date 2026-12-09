use app::http::handlers::{organizations, sessions};
use app::models::User;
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
        .assert_redirect_to(route!(organizations::index)?)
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
