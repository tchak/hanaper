use app::models::User;
use laravel::mail;
use laravel::testing::prelude::*;

use crate::support::passkeys::{Authenticator, add_passkey, confirm_password};
use crate::support::sign_in;

#[laravel::test]
async fn users_confirm_it_is_them_with_their_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;

    app.get("/profile/confirmation")
        .with_cookies_from(&session)
        .await
        .assert_ok()
        .assert_json(json!({ "confirmed": false, "has_passkeys": false }));

    app.post("/profile/confirmation")
        .with_cookies_from(&session)
        .form([("current_password", "not-my-password")])
        .await
        .assert_invalid(&["current_password"]);

    let confirmed = confirm_password(&app, &session).await;

    app.get("/profile/confirmation")
        .with_cookies_from(&confirmed)
        .await
        .assert_json_path("confirmed", true);

    // It lasts a few minutes, not for as long as the session.
    app.travel(6.minutes());

    app.get("/profile/confirmation")
        .with_cookies_from(&confirmed)
        .await
        .assert_json_path("confirmed", false);

    Ok(())
}

#[laravel::test]
async fn users_confirm_it_is_them_with_one_of_their_passkeys(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    let credential = add_passkey(&app, &mut authenticator, &session, "MacBook").await;

    app.travel(6.minutes());

    app.get("/profile/confirmation")
        .with_cookies_from(&session)
        .await
        .assert_json(json!({ "confirmed": false, "has_passkeys": true }));

    // The browser is offered the user's own passkeys only, and has them verify it is the user.
    let options = app
        .get("/profile/confirmation/passkey/options")
        .with_cookies_from(&session)
        .await;

    options
        .assert_ok()
        .assert_json_path("options.userVerification", "required")
        .assert_json_count_at("options.allowCredentials", 1)
        .assert_json_path("options.allowCredentials.0.id", credential["id"].as_str().unwrap());

    let answer = authenticator.sign(options.json()["options"].clone(), &credential["id"], &user);

    app.post("/profile/confirmation/passkey")
        .with_cookies_from(&options)
        .json(json!({ "credential": answer, "remember": false }))
        .await
        .assert_ok();

    app.get("/profile/confirmation")
        .with_cookies_from(&session)
        .await
        .assert_json_path("confirmed", true);

    let passkey = user.passkeys().first_or_fail().await?;
    assert!(passkey.last_used_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_passkey_of_someone_else_confirms_nothing(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    add_passkey(&app, &mut authenticator, &session, "MacBook").await;
    let theirs = add_passkey(&app, &mut authenticator, &sign_in(&app, &stranger).await, "Phone").await;

    app.travel(6.minutes());

    let options = app
        .get("/profile/confirmation/passkey/options")
        .with_cookies_from(&session)
        .await;
    let answer = authenticator.sign(options.json()["options"].clone(), &theirs["id"], &stranger);

    app.post("/profile/confirmation/passkey")
        .with_cookies_from(&options)
        .json(json!({ "credential": answer, "remember": false }))
        .await
        .assert_unprocessable();

    app.get("/profile/confirmation")
        .with_cookies_from(&session)
        .await
        .assert_json_path("confirmed", false);

    Ok(())
}

#[laravel::test]
async fn a_user_without_passkeys_confirms_with_the_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;

    app.get("/profile/confirmation/passkey/options")
        .with_cookies_from(&session)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_session_tries_only_so_many_passwords(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let confirm = |password: &'static str| {
        app.post("/profile/confirmation")
            .acting_as(&user)
            .form([("current_password", password)])
    };

    // Six in a row, as whoever got hold of the session would guess them.
    for _ in 0..6 {
        confirm("not-my-password").await.assert_invalid(&["current_password"]);
    }

    confirm("password").await.assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn nor_many_more_by_waiting_a_minute_each_time(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let confirm = |password: &'static str| {
        app.post("/profile/confirmation")
            .acting_as(&user)
            .form([("current_password", password)])
    };

    for _ in 0..4 {
        for _ in 0..5 {
            confirm("not-my-password").await.assert_invalid(&["current_password"]);
        }

        app.travel(1.minute());
    }

    // The hour gives a try back every three minutes: one, by now.
    confirm("not-my-password").await.assert_invalid(&["current_password"]);
    app.travel(1.minute());

    confirm("password").await.assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn confirming_with_a_passkey_is_throttled(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut authenticator = Authenticator::new();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;

    add_passkey(&app, &mut authenticator, &session, "MacBook").await;

    for _ in 0..30 {
        app.get("/profile/confirmation/passkey/options")
            .with_cookies_from(&session)
            .await
            .assert_ok();
    }

    app.get("/profile/confirmation/passkey/options")
        .with_cookies_from(&session)
        .await
        .assert_too_many_requests();

    for _ in 0..12 {
        app.post("/profile/confirmation/passkey")
            .with_cookies_from(&session)
            .json(json!({ "credential": {}, "remember": false }))
            .await
            .assert_unprocessable();
    }

    app.post("/profile/confirmation/passkey")
        .with_cookies_from(&session)
        .json(json!({ "credential": {}, "remember": false }))
        .await
        .assert_too_many_requests();

    Ok(())
}
