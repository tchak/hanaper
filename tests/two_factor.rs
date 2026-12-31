use app::http::Notice;
use app::http::handlers::profile::two_factor;
use app::http::handlers::{applications, organizations, sessions};
use app::mail::{TwoFactorDisabled, TwoFactorEnabled, WrongCodesEntered};
use app::models::{Locale, Organization, OrganizationInvitation, Team, TeamInvitation, User};
use laravel::auth::{ResetPasswordEmail, TwoFactorAuthenticatable};
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

use crate::support::passkeys::confirm_password;
use crate::support::{confirmed, sign_in};

const SETUP: &str = "/profile/two-factor";

/// Where a user without two-factor authentication is held, on their way to the page.
fn setup_before(page: &str) -> String {
    route!(two_factor::show, next = page).unwrap()
}

/// A session of the user that has just confirmed it is them.
async fn confirmed_session(app: &Application, user: &User) -> TestResponse {
    confirm_password(app, &sign_in(app, user).await).await
}

/// Starts the setup and gives the first code of the authenticator. The response carries the cookie
/// of the session, which is a new one.
async fn set_up(app: &Application, session: &TestResponse) -> TestResponse {
    let started = app.post(SETUP).with_cookies_from(session).from(SETUP).await;
    started.assert_redirect_to(SETUP);

    let turned_on = app
        .post("/profile/two-factor/confirmation")
        .with_cookies_from(&started)
        .from(SETUP)
        .form([("code", spaced(&started.two_factor_code()))])
        .await;
    turned_on.assert_redirect_to(SETUP).assert_valid(&["code"]);

    turned_on
}

/// A code as an authenticator shows it, in two halves.
fn spaced(code: &str) -> String {
    format!("{} {}", &code[..3], &code[3..])
}

fn recovery_codes(user: &User) -> Vec<String> {
    user.two_factor
        .as_ref()
        .expect("the user has two-factor authentication")
        .recovery_codes()
        .to_vec()
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) {
    app.get(SETUP).await.assert_redirect_to("/signin");
    app.post(SETUP).await.assert_redirect_to("/signin");
    app.delete(SETUP).await.assert_redirect_to("/signin");
    app.post("/profile/two-factor/confirmation")
        .await
        .assert_redirect_to("/signin");
    app.post("/profile/two-factor/recovery-codes")
        .await
        .assert_redirect_to("/signin");
    app.post("/profile/two-factor/replacement")
        .await
        .assert_redirect_to("/signin");
}

#[laravel::test]
async fn signing_in_takes_a_code_of_the_authenticator(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let code = user.two_factor.as_ref().unwrap().current_code();

    let challenged = app
        .post("/signin")
        .form([("email", "taylor@example.com"), ("password", "password")])
        .await;
    challenged.assert_redirect_to("/signin/two-factor").assert_guest();

    app.get("/signin/two-factor")
        .with_cookies_from(&challenged)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Sessions/TwoFactor");

    app.post("/signin/two-factor")
        .with_cookies_from(&challenged)
        .form([("code", "not-a-code")])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    // The code is taken as the authenticator shows it, in two halves.
    app.post("/signin/two-factor")
        .with_cookies_from(&challenged)
        .form([("code", spaced(&code))])
        .await
        .assert_redirect_to_route(applications::index, ())
        .assert_authenticated_as(&user);

    // A code is taken once, whoever reads it over the user's shoulder.
    let again = app
        .post("/signin")
        .form([("email", "taylor@example.com"), ("password", "password")])
        .await;

    app.post("/signin/two-factor")
        .with_cookies_from(&again)
        .form([("code", code.as_str())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_recovery_code_signs_in_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = recovery_codes(&user).remove(0);
    let enter = async |code: &str| {
        let challenged = app
            .post("/signin")
            .form([("email", user.email.as_str()), ("password", "password")])
            .await;

        app.post("/signin/two-factor")
            .with_cookies_from(&challenged)
            .form([("code", code)])
            .await
    };

    enter(&code).await.assert_redirect().assert_authenticated_as(&user);
    enter(&code).await.assert_invalid(&["code"]).assert_guest();

    assert_eq!(recovery_codes(&user.fresh().await?.unwrap()).len(), 7);

    Ok(())
}

#[laravel::test]
async fn a_code_is_only_asked_of_whoever_gave_the_password(app: Application) -> laravel::Result<()> {
    app.get("/signin/two-factor")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Sessions/Create")
        .flash("notice", Notice::SignInExpired);

    app.post("/signin/two-factor")
        .form([("code", "123456")])
        .await
        .assert_redirect_to("/signin")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_code_that_comes_too_late_sends_back_to_sign_in_and_says_why(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let challenged = app
        .post("/signin")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await;

    app.travel(11.minutes());

    let late = app
        .post("/signin/two-factor")
        .with_cookies_from(&challenged)
        .form([("code", recovery_codes(&user).remove(0))])
        .await;
    late.assert_redirect_to("/signin").assert_guest();

    app.get("/signin")
        .with_cookies_from(&late)
        .await
        .assert_inertia()
        .flash("notice", Notice::SignInExpired);

    Ok(())
}

#[laravel::test]
async fn an_account_is_only_allowed_so_many_wrong_codes_a_day(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mail = mail::fake();
    let code = recovery_codes(&user).remove(0);
    let enter = async |code: &str| {
        let challenged = app
            .post("/signin")
            .form([("email", user.email.as_str()), ("password", "password")])
            .await;

        app.post("/signin/two-factor")
            .with_cookies_from(&challenged)
            .form([("code", code)])
            .await
    };

    // Waiting out the minute gives five more tries, but only so many times.
    for minute in 0..4 {
        assert!(mail.queued::<WrongCodesEntered>().is_empty());

        for _ in 0..5 {
            enter("not-a-code").await.assert_invalid(&["code"]);
        }

        // Refused for coming too soon, it doesn't count towards the day.
        if minute == 0 {
            enter("not-a-code").await.assert_invalid(&["code"]);
        }

        app.travel(1.minute());
    }

    // Not even the right one is taken, and the owner of the account is told, once.
    enter(&code).await.assert_too_many_requests().assert_guest();
    enter(&code).await.assert_too_many_requests().assert_guest();

    mail.assert_queued_to::<WrongCodesEntered>(&user.email);
    assert_eq!(mail.queued::<WrongCodesEntered>().len(), 1);

    app.travel(1.day());

    enter(&code).await.assert_redirect().assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn giving_the_password_of_an_account_that_takes_a_code_is_no_failed_sign_in(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // More than the wrong passwords an hour allows an account.
    for _ in 0..25 {
        app.post("/signin")
            .form([("email", user.email.as_str()), ("password", "password")])
            .await
            .assert_redirect_to("/signin/two-factor");
    }

    Ok(())
}

#[laravel::test]
async fn a_password_reset_takes_a_code_too(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mail = mail::fake();

    app.post("/forgot-password")
        .form([("email", &user.email)])
        .await
        .assert_redirect();

    let link = mail.queued::<ResetPasswordEmail>()[0].mailable().clone();

    app.post("/reset-password")
        .form([
            ("token", link.token.as_str()),
            ("email", user.email.as_str()),
            ("password", "correct horse battery"),
        ])
        .await
        .assert_redirect_to("/signin/two-factor")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_password_reset_that_takes_a_code_is_told_in_the_language_of_the_next_page(
    app: Application,
) -> laravel::Result<()> {
    let user = create!(User::factory() { locale: Locale::Fr }).await?;
    let mail = mail::fake();

    app.post("/forgot-password")
        .form([("email", &user.email)])
        .await
        .assert_redirect();

    let link = mail.queued::<ResetPasswordEmail>()[0].mailable().clone();
    let reset = app
        .post("/reset-password")
        .header("accept-language", "en-GB")
        .form([
            ("token", link.token.as_str()),
            ("email", user.email.as_str()),
            ("password", "correct horse battery"),
        ])
        .await;

    // The page that asks for the code is a guest's, in the language of the browser.
    app.get("/signin/two-factor")
        .with_cookies_from(&reset)
        .header("accept-language", "en-GB")
        .await
        .assert_inertia()
        .equals("locale", "en-GB")
        .flash("notice", Notice::PasswordReset);

    Ok(())
}

#[laravel::test]
async fn users_set_two_factor_authentication_up(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().without_two_factor().create().await?;
    let session = sign_in(&app, &user).await;

    app.get(SETUP)
        .with_cookies_from(&session)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/TwoFactor")
        .equals("enabled_at", json!(null))
        .equals("setup", json!(null))
        .equals("must_keep", false);

    // Starting takes confirming it is the user.
    app.post(SETUP).with_cookies_from(&session).await.assert_forbidden();

    let session = confirm_password(&app, &session).await;
    let started = app.post(SETUP).with_cookies_from(&session).from(SETUP).await;
    started.assert_redirect_to(SETUP);

    app.get(SETUP)
        .with_cookies_from(&started)
        .await
        .assert_inertia()
        .has("setup.qr_code")
        .has("setup.key")
        .equals("enabled_at", json!(null));

    app.post("/profile/two-factor/confirmation")
        .with_cookies_from(&started)
        .from(SETUP)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    assert!(!user.fresh().await?.unwrap().has_two_factor());

    let turned_on = app
        .post("/profile/two-factor/confirmation")
        .with_cookies_from(&started)
        .from(SETUP)
        .form([("code", started.two_factor_code())])
        .await;
    turned_on.assert_redirect_to(SETUP);

    let user = user.fresh().await?.unwrap();
    assert!(user.has_two_factor());

    mail.assert_queued_where::<TwoFactorEnabled>(|queued| {
        queued.has_to(&user.email) && queued.subject() == "Two-factor authentication was turned on"
    });

    // The recovery codes are shown once.
    let shown = app.get(SETUP).with_cookies_from(&turned_on).await;
    shown
        .assert_inertia()
        .has("enabled_at")
        .equals("setup", json!(null))
        .equals("recovery_codes", json!(recovery_codes(&user)))
        .flash("notice", Notice::TwoFactorEnabled);

    app.get(SETUP)
        .with_cookies_from(&shown)
        .await
        .assert_inertia()
        .equals("recovery_codes", json!(null));

    Ok(())
}

#[laravel::test]
async fn setting_it_up_takes_a_confirmed_address(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;

    app.get(SETUP)
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");
    app.post(SETUP)
        .acting_as(&user)
        .with_session(confirmed())
        .await
        .assert_redirect_to("/verify-email");

    Ok(())
}

#[laravel::test]
async fn a_setup_can_be_given_up(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let session = confirmed_session(&app, &user).await;
    let started = app.post(SETUP).with_cookies_from(&session).await;

    let given_up = app.delete(SETUP).with_cookies_from(&started).from(SETUP).await;
    given_up.assert_redirect_to(SETUP);

    app.get(SETUP)
        .with_cookies_from(&given_up)
        .await
        .assert_inertia()
        .equals("setup", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_setup_only_leads_on_to_a_page_of_the_application(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let next = async |next: &str| {
        app.get(route!(two_factor::show, next = next).unwrap())
            .acting_as(&user)
            .await
    };

    next("/teams?page=2")
        .await
        .assert_inertia()
        .equals("next", "/teams?page=2");

    for elsewhere in [
        "https://example.com",
        "//example.com",
        "/\\example.com",
        // A browser reads an address without its tabs and line breaks.
        "/\t/example.com",
        "/\n/example.com",
        "javascript:alert(1)",
    ] {
        next(elsewhere).await.assert_inertia().equals("next", json!(null));
    }

    Ok(())
}

#[laravel::test]
async fn only_a_user_who_was_offered_the_setup_can_skip_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let member = User::factory().without_two_factor().create().await?;
    Organization::factory().with_member(&member).create().await?;

    let offered = route!(two_factor::show, next = "/applications", optional = "true")?;

    app.get(&offered)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("can_skip", true);

    app.get(setup_before("/applications"))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("can_skip", false);

    // A member has to set it up, wherever they come from.
    app.get(&offered)
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("can_skip", false);

    Ok(())
}

#[laravel::test]
async fn creating_an_organization_takes_two_factor_authentication(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;

    // The list is where an invitation waits, so it is open.
    app.get("/organizations").acting_as(&user).await.assert_ok();

    app.get("/organizations/create")
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/TwoFactor")
        .equals("next", "/organizations/create")
        // Skipping it would only lead back here.
        .equals("can_skip", false)
        .flash("notice", Notice::TwoFactorRequired);

    // A form that was sent leads back to the page it was on, which the browser names: the session
    // only knows the last page it loaded whole.
    let loaded = app.get("/applications").acting_as(&user).await;

    app.post("/organizations")
        .acting_as(&user)
        .with_cookies_from(&loaded)
        .from("/organizations")
        .form([("name", "Acme")])
        .await
        .assert_redirect_to(setup_before("/organizations"));

    app.assert_database_count("organizations", 0).await;

    Ok(())
}

#[laravel::test]
async fn joining_an_organization_or_a_team_takes_two_factor_authentication(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let acme = Organization::factory().create().await?;
    let rockets = Team::factory().create().await?;
    let to_acme = create!(OrganizationInvitation::factory() { organization: &acme, email: user.email.clone() }).await?;
    let to_rockets = create!(TeamInvitation::factory() { team: &rockets, email: user.email.clone() }).await?;
    let acme_invitation = format!("/organizations/{}/invitations/{}", acme.id, to_acme.id);
    let rockets_invitation = format!("/teams/{}/invitations/{}", rockets.id, to_rockets.id);

    app.get("/teams").acting_as(&user).await.assert_ok();

    app.post(format!("{acme_invitation}/acceptance"))
        .acting_as(&user)
        .from("/organizations")
        .await
        .assert_redirect_to(setup_before("/organizations"));
    app.post(format!("{rockets_invitation}/acceptance"))
        .acting_as(&user)
        .from("/teams")
        .await
        .assert_redirect_to(setup_before("/teams"));

    app.assert_database_count("organization_memberships", 0).await;
    app.assert_database_count("team_memberships", 0).await;
    assert!(!user.must_keep_two_factor().await?);

    // Declining takes nothing.
    app.post(format!("{acme_invitation}/rejection"))
        .acting_as(&user)
        .await
        .assert_redirect_to_route(organizations::index, ());

    // Once it is set up, the invitation is theirs to accept.
    let session = set_up(&app, &confirmed_session(&app, &user).await).await;

    app.post(format!("{rockets_invitation}/acceptance"))
        .with_cookies_from(&session)
        .await
        .assert_redirect_to(format!("/teams/{}", rockets.id));

    assert!(user.must_keep_two_factor().await?);

    Ok(())
}

#[laravel::test]
async fn a_member_without_two_factor_authentication_is_held_at_its_setup(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let acme = Organization::factory().with_member(&user).create().await?;
    let page = format!("/organizations/{}/members", acme.id);

    app.get(&page)
        .acting_as(&user)
        .await
        .assert_redirect_to(setup_before(&page));

    // What a page asks for behind the scenes is refused rather than sent elsewhere.
    app.get(format!("/organizations/{}/path-suggestion?name=Grants", acme.id))
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_forbidden();

    app.get(SETUP)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("must_keep", true);

    // What an applicant does stays open.
    app.get("/applications").acting_as(&user).await.assert_ok();
    app.get("/profile").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn users_turn_two_factor_authentication_off(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;

    // It takes confirming it is the user.
    app.delete(SETUP).with_cookies_from(&session).await.assert_forbidden();
    assert!(user.fresh().await?.unwrap().has_two_factor());

    let session = confirm_password(&app, &session).await;

    app.delete(SETUP)
        .with_cookies_from(&session)
        .from(SETUP)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/TwoFactor")
        .equals("enabled_at", json!(null))
        .flash("notice", Notice::TwoFactorDisabled);

    assert!(!user.fresh().await?.unwrap().has_two_factor());

    mail.assert_queued_where::<TwoFactorDisabled>(|queued| {
        queued.has_to(&user.email) && queued.subject() == "Two-factor authentication was turned off"
    });

    // The password alone signs in again.
    app.post("/signin")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn members_cannot_turn_two_factor_authentication_off(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let manager = User::factory().create().await?;
    let reviewer = User::factory().create().await?;
    Organization::factory().with_member(&manager).create().await?;
    Team::factory().with_member(&reviewer).create().await?;

    for member in [&manager, &reviewer] {
        let session = confirmed_session(&app, member).await;

        app.get(SETUP)
            .with_cookies_from(&session)
            .await
            .assert_inertia()
            .equals("must_keep", true);

        app.delete(SETUP).with_cookies_from(&session).await.assert_conflict();

        assert!(member.fresh().await?.unwrap().has_two_factor());
    }

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn members_replace_their_authenticator(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let acme = Organization::factory().with_member(&user).create().await?;
    let page = format!("/organizations/{}", acme.id);
    let session = sign_in(&app, &user).await;

    app.post("/profile/two-factor/replacement")
        .with_cookies_from(&session)
        .await
        .assert_forbidden();

    let session = confirm_password(&app, &session).await;
    let replaced = app
        .post("/profile/two-factor/replacement")
        .with_cookies_from(&session)
        .from(SETUP)
        .await;
    replaced.assert_redirect_to(SETUP);

    assert!(!user.fresh().await?.unwrap().has_two_factor());
    mail.assert_queued_to::<TwoFactorDisabled>(&user.email);

    // The setup of the next one has started, and they are held at it until it is done.
    app.get(SETUP)
        .with_cookies_from(&replaced)
        .await
        .assert_inertia()
        .has("setup.key")
        .flash("notice", Notice::TwoFactorReplaced);
    app.get(&page)
        .with_cookies_from(&replaced)
        .await
        .assert_redirect_to(setup_before(&page));

    let turned_on = app
        .post("/profile/two-factor/confirmation")
        .with_cookies_from(&replaced)
        .from(SETUP)
        .form([("code", replaced.two_factor_code())])
        .await;
    turned_on.assert_redirect_to(SETUP);

    let replaced_by = user.fresh().await?.unwrap();
    assert!(replaced_by.has_two_factor());
    assert_ne!(recovery_codes(&replaced_by), recovery_codes(&user));

    app.get(&page).with_cookies_from(&turned_on).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn users_replace_their_recovery_codes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let session = sign_in(&app, &user).await;
    let before = recovery_codes(&user.fresh().await?.unwrap());

    app.post("/profile/two-factor/recovery-codes")
        .with_cookies_from(&session)
        .await
        .assert_forbidden();

    let session = confirm_password(&app, &session).await;
    let replaced = app
        .post("/profile/two-factor/recovery-codes")
        .with_cookies_from(&session)
        .from(SETUP)
        .await;
    replaced.assert_redirect_to(SETUP);

    let after = recovery_codes(&user.fresh().await?.unwrap());
    assert_eq!(after.len(), 8);
    assert!(after.iter().all(|code| !before.contains(code)));

    app.get(SETUP)
        .with_cookies_from(&replaced)
        .await
        .assert_inertia()
        .equals("recovery_codes", json!(after))
        .flash("notice", Notice::RecoveryCodesRegenerated);

    Ok(())
}

#[laravel::test]
async fn the_security_page_tells_whether_it_is_on(app: Application) -> laravel::Result<()> {
    let with = User::factory().create().await?;
    let without = User::factory().without_two_factor().create().await?;
    let unverified = User::factory().unverified().create().await?;

    app.get("/profile/security")
        .acting_as(&with)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Profile/Security")
        .has("two_factor_enabled_at")
        .equals("is_verified", true);
    app.get("/profile/security")
        .acting_as(&without)
        .await
        .assert_inertia()
        .equals("two_factor_enabled_at", json!(null))
        .equals("is_verified", true);
    app.get("/profile/security")
        .acting_as(&unverified)
        .await
        .assert_inertia()
        .equals("is_verified", false);

    Ok(())
}

#[laravel::test]
async fn signing_out_leaves_no_setup_behind(app: Application) -> laravel::Result<()> {
    let user = User::factory().without_two_factor().create().await?;
    let session = confirmed_session(&app, &user).await;
    let started = app.post(SETUP).with_cookies_from(&session).await;

    app.post("/signout")
        .with_cookies_from(&started)
        .await
        .assert_redirect_to_route(sessions::create, ());

    app.get(SETUP)
        .with_cookies_from(&sign_in(&app, &user).await)
        .await
        .assert_inertia()
        .equals("setup", json!(null));

    Ok(())
}
