use app::http::Notice;
use app::mail::PasswordChanged;
use app::models::{User, UserSession};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::support::confirmed;
use crate::support::passkeys::confirm_password;

const FIREFOX_ON_WINDOWS: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0";
const SAFARI_ON_IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1";

/// Sessions are kept in memory in tests, and in the `sessions` table for the tests about that table.
fn app_with_database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

/// Signs the user in from Firefox on Windows. The response carries the session's cookie.
async fn sign_in(app: &Application, user: &User) -> TestResponse {
    let response = app
        .post("/signin")
        .header("user-agent", FIREFOX_ON_WINDOWS)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    response.assert_redirect();

    response
}

/// A session the user has in Safari on an iPhone, last used that many minutes ago.
async fn session_on_iphone(user: &User, id: &str, minutes_ago: i64) -> laravel::Result<UserSession> {
    create!(UserSession {
        id,
        user_id: user.id,
        ip_address: "203.0.113.7",
        user_agent: SAFARI_ON_IPHONE,
        payload: "",
        last_activity: laravel::now().minus(minutes_ago.minutes()).timestamp(),
    })
    .await
}

async fn session_ids_of(user: &User) -> laravel::Result<Vec<String>> {
    UserSession::query()
        .filter(UserSession::of(user))
        .order_by(UserSession::id)
        .pluck(UserSession::id)
        .await
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) -> laravel::Result<()> {
    app.get("/profile").await.assert_redirect_to("/signin");
    app.put("/profile/password").await.assert_redirect_to("/signin");
    app.delete("/profile/sessions/anything")
        .await
        .assert_redirect_to("/signin");
    app.delete("/profile/other-sessions")
        .await
        .assert_redirect_to("/signin");

    Ok(())
}

#[laravel::test]
async fn users_open_their_profile_before_confirming_their_email(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get("/profile")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Show");

    Ok(())
}

#[laravel::test]
async fn a_password_is_changed_only_so_many_times_an_hour(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let change = || {
        app.put("/profile/password")
            .acting_as(&user)
            .with_session(confirmed())
            .form([("password", "short")])
    };

    // Each change writes to an address that may be somebody else's.
    for _ in 0..4 {
        for _ in 0..5 {
            change().await.assert_invalid(&["password"]);
        }

        app.travel(1.minute());
    }

    // The hour gives a change back every three minutes: one, by now.
    change().await.assert_invalid(&["password"]);
    app.travel(1.minute());

    change().await.assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn users_change_their_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;

    // Being signed in isn't enough: someone who got hold of a session mustn't lock the user out.
    app.put("/profile/password")
        .acting_as(&user)
        .form([("password", "correct horse battery")])
        .await
        .assert_forbidden();
    app.put("/profile/password")
        .acting_as(&user)
        .with_session(confirmed())
        .form([("password", "short")])
        .await
        .assert_invalid(&["password"]);
    app.put("/profile/password")
        .acting_as(&user)
        .with_session(confirmed())
        .await
        .assert_invalid(&["password"]);

    assert!(mail.queued::<PasswordChanged>().is_empty());

    app.put("/profile/password")
        .acting_as(&user)
        .with_session(confirmed())
        .form([("password", "correct horse battery")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Security")
        .flash("notice", Notice::PasswordChanged);

    // The user is told by email, in case the change isn't theirs.
    mail.assert_queued_where::<PasswordChanged>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.subject() == "Your password was changed"
            && queued
                .html()
                .is_some_and(|html| html.contains("was changed on") && html.contains("UTC"))
    });

    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "password")])
        .await
        .assert_invalid(&["email"]);
    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "correct horse battery")])
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn the_profile_lists_the_browsers_a_user_is_signed_in_from(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let stranger = User::factory().create().await?;

    session_on_iphone(&user, "iphone-session-id", 10).await?;
    // A session that hasn't been used for longer than sessions last is over.
    let lifetime = laravel::config().session.lifetime.as_secs() as i64 / 60;
    session_on_iphone(&user, "expired-session-id", lifetime + 60).await?;
    session_on_iphone(&stranger, "stranger-session-id", 10).await?;

    let signed_in = sign_in(&app, &user).await;

    let response = app
        .get("/profile/security")
        .header("user-agent", FIREFOX_ON_WINDOWS)
        .with_cookies_from(&signed_in)
        .await;

    response
        .assert_ok()
        .assert_inertia()
        .component("Profile/Security")
        .has_count("sessions", 2)
        // The session being used comes first.
        .equals("sessions.0.current", true)
        .equals("sessions.0.device.browser", "Firefox")
        .equals("sessions.0.device.system", "Windows 10")
        .equals("sessions.0.device.mobile", false)
        .equals("sessions.1.current", false)
        .equals("sessions.1.key", UserSession::key_of("iphone-session-id"))
        .equals("sessions.1.device.browser", "Safari")
        .equals("sessions.1.device.system", "iPhone")
        .equals("sessions.1.device.mobile", true)
        .equals("sessions.1.ip_address", "203.0.113.7");

    // A session's ID is what signs its browser in, so the page never gets it.
    assert!(!response.text().contains("iphone-session-id"));

    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn users_sign_out_of_another_browser(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let stranger = User::factory().create().await?;

    session_on_iphone(&user, "iphone-session-id", 10).await?;
    session_on_iphone(&stranger, "stranger-session-id", 10).await?;

    let signed_in = sign_in(&app, &user).await;
    let session = |id: &str| format!("/profile/sessions/{}", UserSession::key_of(id));

    // Nobody ends a session that isn't theirs, nor one that doesn't exist.
    app.delete(session("stranger-session-id"))
        .with_cookies_from(&signed_in)
        .await
        .assert_not_found();
    app.delete(session("no-such-session-id"))
        .with_cookies_from(&signed_in)
        .await
        .assert_not_found();
    // A session's ID doesn't name it.
    app.delete("/profile/sessions/iphone-session-id")
        .with_cookies_from(&signed_in)
        .await
        .assert_not_found();

    assert_eq!(session_ids_of(&user).await?.len(), 2);
    assert_eq!(session_ids_of(&stranger).await?, ["stranger-session-id"]);

    app.delete(session("iphone-session-id"))
        .with_cookies_from(&signed_in)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Security")
        .has_count("sessions", 1)
        .equals("sessions.0.current", true)
        .flash("notice", Notice::SessionEnded);

    // The session being used ends by signing out.
    let current = session_ids_of(&user).await?;
    assert_eq!(current.len(), 1);

    app.delete(session(&current[0]))
        .with_cookies_from(&signed_in)
        .await
        .assert_conflict();

    assert_eq!(session_ids_of(&user).await?, current);

    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn users_sign_out_of_their_other_browsers(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let stranger = User::factory().create().await?;

    session_on_iphone(&user, "iphone-session-id", 10).await?;
    session_on_iphone(&user, "ipad-session-id", 20).await?;
    session_on_iphone(&stranger, "stranger-session-id", 10).await?;

    let signed_in = sign_in(&app, &user).await;

    app.delete("/profile/other-sessions")
        .with_cookies_from(&signed_in)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Security")
        .has_count("sessions", 1)
        .equals("sessions.0.current", true)
        .flash("notice", Notice::OtherSessionsEnded);

    assert_eq!(session_ids_of(&user).await?.len(), 1);
    assert_eq!(session_ids_of(&stranger).await?, ["stranger-session-id"]);

    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn changing_the_password_signs_other_browsers_out(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let user = User::factory().without_two_factor().create().await?;

    session_on_iphone(&user, "iphone-session-id", 10).await?;

    let signed_in = confirm_password(&app, &sign_in(&app, &user).await).await;

    app.put("/profile/password")
        .with_cookies_from(&signed_in)
        .form([("password", "correct horse battery")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Security")
        .has_count("sessions", 1)
        .equals("sessions.0.current", true);

    Ok(())
}
