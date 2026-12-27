use app::http::Notice;
use app::http::handlers::{applications, organizations};
use app::models::User;
use laravel::auth::{MustVerifyEmail, VerificationEmail};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_signup_page_renders(app: Application) {
    app.get("/signup")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Registrations/Create");
}

#[laravel::test]
async fn guests_can_sign_up(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let response = app
        .post("/signup")
        .form([("email", "Taylor@Example.com"), ("password", "correct horse")])
        .await;

    let user = User::first_where(User::email.eq("taylor@example.com"))
        .await?
        .expect("the user is created with a lowercased email");

    // A new user has no repository and no team, so they start on their applications.
    response
        .assert_redirect_to_route(applications::index, ())
        .assert_authenticated_as(&user);

    assert!(!user.has_verified_email());
    mail.assert_queued_to::<VerificationEmail>("taylor@example.com");

    Ok(())
}

#[laravel::test]
async fn signing_up_requires_an_unused_email(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "taylor@example.com" }).await?;

    app.post("/signup")
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn signing_up_requires_a_long_enough_password(app: Application) {
    app.post("/signup")
        .form([("email", "taylor@example.com"), ("password", "short")])
        .await
        .assert_invalid(&["password"])
        .assert_guest();

    app.assert_database_count("users", 0).await;
}

#[laravel::test]
async fn signing_up_tells_the_user_to_confirm_their_email(app: Application) {
    let _mail = mail::fake();

    app.post("/signup")
        .form([("email", "taylor@example.com"), ("password", "correct horse")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Index")
        .flash("notice", Notice::AccountCreated);
}

#[laravel::test]
async fn signed_in_users_are_sent_away_from_the_signup_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/signup")
        .acting_as(&user)
        .await
        .assert_redirect_to_route(organizations::index, ());

    Ok(())
}

#[laravel::test]
async fn signing_up_is_throttled(app: Application) {
    let sign_up = |number: usize| {
        app.post("/signup").form([
            ("email", format!("taylor{number}@example.com")),
            ("password", "correct horse battery".to_owned()),
        ])
    };

    for number in 0..6 {
        sign_up(number).await.assert_redirect();
    }

    sign_up(6).await.assert_too_many_requests();

    app.assert_database_count("users", 6).await;
}

#[laravel::test]
async fn signing_up_twice_at_once_makes_one_account(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let sign_up = || {
        app.post("/signup")
            .json(json!({ "email": "taylor@example.com", "password": "correct horse" }))
    };

    // Neither finds the address taken, and the database refuses the second to write it.
    let (first, second) = tokio::join!(sign_up(), sign_up());

    first.assert_redirect_to_route(applications::index, ());
    second.assert_invalid(&["email"]).assert_guest();

    app.assert_database_count("users", 1).await;

    Ok(())
}
