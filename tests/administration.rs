use app::http::Notice;
use app::models::{
    AccessGrant, AccessToken, AccountEvent, AccountEventKind, Organization, User, UserEmail, UserSession,
};
use laravel::auth::TwoFactorAuthenticatable;
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::{confirmed, sign_in};

/// Sessions are kept in memory in tests, and in the `sessions` table for the tests about that table.
fn app_with_database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

fn account(user: &User) -> String {
    format!("/admin/users/{}", user.id)
}

async fn events_of(user: &User) -> laravel::Result<Vec<AccountEvent>> {
    user.account_events()
        .order_by(AccountEvent::created_at)
        .order_by(AccountEvent::id)
        .get()
        .await
}

#[laravel::test]
async fn the_administration_is_not_there_for_anyone_else(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    app.get("/admin/users").await.assert_redirect_to("/signin");

    app.get("/admin/users").acting_as(&user).await.assert_not_found();
    app.get(account(&other)).acting_as(&user).await.assert_not_found();

    for action in ["lock", "administrator"] {
        let url = format!("{}/{action}", account(&other));

        app.post(&url)
            .acting_as(&user)
            .with_session(confirmed())
            .form([("reason", "Because")])
            .await
            .assert_not_found();
        app.delete(&url)
            .acting_as(&user)
            .with_session(confirmed())
            .await
            .assert_not_found();
    }

    assert!(events_of(&other).await?.is_empty());
    assert!(!other.fresh().await?.expect("the user exists").is_locked());

    Ok(())
}

#[laravel::test]
async fn an_administrator_without_two_factor_authentication_is_held_at_its_setup(
    app: Application,
) -> laravel::Result<()> {
    let administrator = User::factory().administrator().without_two_factor().create().await?;

    app.get("/admin/users")
        .acting_as(&administrator)
        .await
        .assert_redirect_to("/profile/two-factor?next=%2Fadmin%2Fusers");

    app.get("/admin/users")
        .acting_as(&administrator)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Profile/TwoFactor")
        .equals("must_keep", true)
        .flash("notice", Notice::TwoFactorRequiredToAdminister);

    Ok(())
}

#[laravel::test]
async fn administrators_cannot_turn_two_factor_authentication_off(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;

    app.delete("/profile/two-factor")
        .acting_as(&administrator)
        .with_session(confirmed())
        .await
        .assert_conflict();

    assert!(administrator.fresh().await?.expect("the user exists").has_two_factor());

    Ok(())
}

#[laravel::test]
async fn the_header_leads_administrators_to_the_administration(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;

    app.get("/profile")
        .acting_as(&administrator)
        .await
        .assert_inertia()
        .equals("auth.user.is_administrator", true);
    app.get("/profile")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("auth.user.is_administrator", false);

    Ok(())
}

#[laravel::test]
async fn administrators_list_the_accounts(app: Application) -> laravel::Result<()> {
    let administrator = create!(User::factory().administrator() { email: "abigail@example.com" }).await?;
    let taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    create!(User::factory().locked() { email: "mallory@example.com" }).await?;
    create!(User::factory().unverified() { email: "newcomer@example.com" }).await?;
    create!(UserEmail {
        user: &taylor,
        email: "taylor@work.example",
        verified_at: laravel::now(),
    })
    .await?;
    Organization::factory().with_member(&taylor).create().await?;

    let list = |query: &str| app.get(format!("/admin/users{query}")).acting_as(&administrator);

    list("")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users/Index")
        .equals("users.total", 4);

    // By any of their addresses, however it is typed.
    list("?search=WORK.example")
        .await
        .assert_inertia()
        .equals("users.total", 1)
        .equals("users.data.0.email", "taylor@example.com")
        .equals("users.data.0.organizations", 1)
        .equals("users.data.0.is_confirmed", true)
        .equals("users.data.0.has_two_factor", true)
        .equals("users.data.0.is_administrator", false)
        .equals("users.data.0.is_locked", false)
        .equals("filters.search", "work.example");

    list("?only=locked")
        .await
        .assert_inertia()
        .equals("users.total", 1)
        .equals("users.data.0.email", "mallory@example.com")
        .equals("users.data.0.is_locked", true);

    list("?only=administrators")
        .await
        .assert_inertia()
        .equals("users.total", 1)
        .equals("users.data.0.email", "abigail@example.com");

    list("?only=administrators&search=taylor")
        .await
        .assert_inertia()
        .equals("users.total", 0);

    list("?search=newcomer")
        .await
        .assert_inertia()
        .equals("users.data.0.is_confirmed", false)
        .equals("users.data.0.has_two_factor", false);

    // A filter there isn't lists them all.
    list("?only=everyone").await.assert_inertia().equals("users.total", 4);

    Ok(())
}

#[laravel::test]
async fn a_long_list_of_accounts_keeps_its_filters_from_page_to_page(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    User::factory().locked().count(26).create().await?;

    app.get("/admin/users?only=locked")
        .acting_as(&administrator)
        .await
        .assert_inertia()
        .has_count("users.data", 25)
        .equals("users.last_page", 2)
        .equals(
            "users.next_page_url",
            format!("{}/admin/users?only=locked&page=2", laravel::config().app.url),
        );

    Ok(())
}

#[laravel::test]
async fn administrators_read_an_account_but_nothing_of_what_it_holds(app: Application) -> laravel::Result<()> {
    let administrator = create!(User::factory().administrator() { email: "abigail@example.com" }).await?;
    let mut taylor = create!(User::factory() { email: "taylor@example.com" }).await?;
    create!(UserEmail {
        user: &taylor,
        email: "taylor@work.example",
    })
    .await?;
    create!(Organization::factory().with_member(&taylor) { name: "Acme" }).await?;
    taylor.lock(&administrator, "Sends spam to applicants").await?;

    app.get(account(&taylor))
        .acting_as(&administrator)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users/Show")
        .equals("title", "taylor@example.com")
        .equals("user.email", "taylor@example.com")
        .equals("user.has_two_factor", true)
        .equals("user.administrator_since", json!(null))
        .has("user.locked_at")
        .equals(
            "emails",
            json!([
                { "email": "taylor@example.com", "is_confirmed": true, "is_primary": true },
                { "email": "taylor@work.example", "is_confirmed": false, "is_primary": false },
            ]),
        )
        .equals("organizations", json!(["Acme"]))
        .has_count("events", 1)
        .equals("events.0.kind", "locked")
        .equals("events.0.administrator", "abigail@example.com")
        .equals("events.0.reason", "Sends spam to applicants")
        .equals("can", json!({ "lock": true, "promote": false, "demote": true }));

    // Their own, which they neither lock nor take the role from.
    app.get(account(&administrator))
        .acting_as(&administrator)
        .await
        .assert_inertia()
        .has("user.administrator_since")
        .equals("can", json!({ "lock": false, "promote": true, "demote": false }));

    Ok(())
}

#[laravel::test]
async fn locking_an_account_takes_proving_who_asks_and_saying_why(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;
    let lock = format!("{}/lock", account(&user));

    app.post(&lock)
        .acting_as(&administrator)
        .form([("reason", "Sends spam to applicants")])
        .await
        .assert_forbidden();

    app.post(&lock)
        .acting_as(&administrator)
        .with_session(confirmed())
        .form([("reason", "")])
        .await
        .assert_invalid(&["reason"]);

    assert!(!user.fresh().await?.expect("the user exists").is_locked());
    assert!(events_of(&user).await?.is_empty());

    Ok(())
}

#[laravel::test(app = app_with_database_sessions)]
async fn locking_an_account_ends_its_sessions_and_revokes_its_tokens(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let mut grant = AccessGrant::factory().for_(AccessGrant::user, &user).create().await?;
    let token = AccessToken::issue(&mut grant, "Script", laravel::now().plus(30.days()).timestamp()).await?;

    let session = sign_in(&app, &user).await;
    sign_in(&app, &other).await;

    app.get("/api/user").token(&token).await.assert_ok();

    app.post(format!("{}/lock", account(&user)))
        .acting_as(&administrator)
        .with_session(confirmed())
        .form([("reason", "Sends spam to applicants")])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Admin/Users/Show")
        .has("user.locked_at")
        .flash("notice", Notice::UserLocked);

    let events = events_of(&user).await?;

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, AccountEventKind::Locked);
    assert_eq!(events[0].administrator_id, Some(administrator.id));
    assert_eq!(events[0].reason.as_deref(), Some("Sends spam to applicants"));

    assert_eq!(UserSession::query().filter(UserSession::of(&user)).count().await?, 0);
    assert_eq!(UserSession::query().filter(UserSession::of(&other)).count().await?, 1);
    assert!(grant.fresh().await?.is_none());

    app.get("/api/user").token(&token).await.assert_unauthorized();
    let page = app
        .get("/profile")
        .with_cookies_from(&session)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia();

    page.component("Sessions/Create");
    assert!(
        page.page().clear_history,
        "the Back button shows nothing of what the session had open"
    );

    Ok(())
}

#[laravel::test]
async fn a_locked_account_is_signed_out_however_it_got_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().locked().create().await?;

    // Its password and its codes are the right ones still.
    let session = sign_in(&app, &user).await;

    let page = app
        .get("/profile")
        .with_cookies_from(&session)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_guest()
        .assert_inertia();

    page.component("Sessions/Create").flash("notice", Notice::AccountLocked);
    assert!(
        page.page().clear_history,
        "the Back button shows nothing of what they had open"
    );

    // What asks for no page is told so, and signed out all the same.
    let session = sign_in(&app, &user).await;
    let refused = app
        .get("/profile/confirmation")
        .with_cookies_from(&session)
        .header("accept", "application/json")
        .await;

    refused.assert_forbidden().assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_token_of_a_locked_account_is_refused(app: Application) -> laravel::Result<()> {
    let mut user = User::factory().create().await?;
    let mut grant = AccessGrant::factory().for_(AccessGrant::user, &user).create().await?;
    let token = AccessToken::issue(&mut grant, "Script", laravel::now().plus(30.days()).timestamp()).await?;

    // One that outlived the lock, which revokes those there are.
    laravel::model::update!(user {
        locked_at: laravel::now(),
    })
    .await?;

    app.get("/api/user").token(&token).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn unlocking_an_account_lets_its_user_back_in(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let mut user = User::factory().create().await?;
    let lock = format!("{}/lock", account(&user));

    user.lock(&administrator, "Sends spam to applicants").await?;

    app.delete(&lock).acting_as(&administrator).await.assert_forbidden();

    app.delete(&lock)
        .acting_as(&administrator)
        .with_session(confirmed())
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("user.locked_at", json!(null))
        .flash("notice", Notice::UserUnlocked);

    let kinds: Vec<_> = events_of(&user).await?.iter().map(|event| event.kind).collect();

    assert_eq!(kinds, [AccountEventKind::Locked, AccountEventKind::Unlocked]);

    let session = sign_in(&app, &user).await;

    app.get("/profile").with_cookies_from(&session).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn administrators_cannot_lock_themselves(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;

    app.post(format!("{}/lock", account(&administrator)))
        .acting_as(&administrator)
        .with_session(confirmed())
        .form([("reason", "By mistake")])
        .await
        .assert_forbidden();

    assert!(!administrator.fresh().await?.expect("the user exists").is_locked());

    Ok(())
}

#[laravel::test]
async fn administrators_make_others_administrators(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().create().await?;
    let role = format!("{}/administrator", account(&user));

    app.post(&role).acting_as(&administrator).await.assert_forbidden();

    app.post(&role)
        .acting_as(&administrator)
        .with_session(confirmed())
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .has("user.administrator_since")
        .flash("notice", Notice::AdministratorAdded);

    let user = user.fresh().await?.expect("the user exists");
    let events = events_of(&user).await?;

    assert!(user.is_administrator());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, AccountEventKind::AdministratorAdded);
    assert_eq!(events[0].administrator_id, Some(administrator.id));

    // They administer the platform from then on.
    app.get("/admin/users").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_account_with_an_unconfirmed_address_cannot_administer_the_platform(
    app: Application,
) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let user = User::factory().unverified().create().await?;

    app.post(format!("{}/administrator", account(&user)))
        .acting_as(&administrator)
        .with_session(confirmed())
        .await
        .assert_forbidden();

    assert!(!user.fresh().await?.expect("the user exists").is_administrator());

    Ok(())
}

#[laravel::test]
async fn a_locked_account_cannot_be_made_an_administrator(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let user = create!(User::factory().locked() { email: "mallory@example.com" }).await?;

    app.post(format!("{}/administrator", account(&user)))
        .acting_as(&administrator)
        .with_session(confirmed())
        .await
        .assert_forbidden();
    app.command("admin:add mallory@example.com")
        .await
        .assert_failed()
        .assert_error_output_contains("is locked");

    assert!(!user.fresh().await?.expect("the user exists").is_administrator());

    Ok(())
}

#[laravel::test]
async fn administrators_take_the_role_back_from_others_only(app: Application) -> laravel::Result<()> {
    let administrator = User::factory().administrator().create().await?;
    let other = User::factory().administrator().create().await?;

    app.delete(format!("{}/administrator", account(&administrator)))
        .acting_as(&administrator)
        .with_session(confirmed())
        .await
        .assert_forbidden();

    assert!(
        administrator
            .fresh()
            .await?
            .expect("the user exists")
            .is_administrator()
    );

    app.delete(format!("{}/administrator", account(&other)))
        .acting_as(&administrator)
        .with_session(confirmed())
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .equals("user.administrator_since", json!(null))
        .flash("notice", Notice::AdministratorRemoved);

    let events = events_of(&other).await?;

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, AccountEventKind::AdministratorRemoved);

    let other = other.fresh().await?.expect("the user exists");

    app.get("/admin/users").acting_as(&other).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_administrator_who_lost_the_role_meanwhile_changes_nothing(_app: Application) -> laravel::Result<()> {
    let mut first = User::factory().administrator().create().await?;
    let mut second = User::factory().administrator().create().await?;
    // As each was when they asked to take the role from the other.
    let (first_then, second_then) = (first.clone(), second.clone());

    assert!(second.remove_administrator(&first_then).await?);

    let refused = first.remove_administrator(&second_then).await;

    assert_eq!(refused.unwrap_err().status(), StatusCode::NOT_FOUND);
    assert!(first.fresh().await?.expect("the user exists").is_administrator());

    let mut user = User::factory().create().await?;

    assert!(user.lock(&second_then, "Out of spite").await.is_err());
    assert!(!user.fresh().await?.expect("the user exists").is_locked());

    Ok(())
}

#[laravel::test]
async fn the_first_administrator_is_made_from_the_command_line(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "abigail@example.com" }).await?;

    app.command("admin:add Abigail@Example.com")
        .await
        .assert_successful()
        .assert_error_output_contains("now administers the platform");

    let user = user.fresh().await?.expect("the user exists");
    let events = events_of(&user).await?;

    assert!(user.is_administrator());
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, AccountEventKind::AdministratorAdded);
    assert_eq!(events[0].administrator_id, None);

    // Asked again, it has nothing to do.
    app.command("admin:add abigail@example.com")
        .await
        .assert_successful()
        .assert_error_output_contains("already");

    assert_eq!(events_of(&user).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_command_line_makes_no_administrator_of_an_address_nobody_confirmed(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "newcomer@example.com" }).await?;

    app.command("admin:add newcomer@example.com").await.assert_failed();
    app.command("admin:add nobody@example.com").await.assert_failed();

    assert!(!user.fresh().await?.expect("the user exists").is_administrator());

    Ok(())
}
