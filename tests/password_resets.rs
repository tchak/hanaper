use app::http::Notice;
use app::http::handlers::{organizations, password_reset_links};
use app::mail::PasswordChanged;
use app::models::{Organization, OrganizationInvitation, User, UserEmail};
use laravel::auth::{MustVerifyEmail, ResetPasswordEmail};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

/// Asks for a reset link, and returns what the email carries: the link and its token.
async fn reset_link(app: &Application, email: &str) -> ResetPasswordEmail {
    let mail = mail::fake();

    app.post("/forgot-password")
        .form([("email", email)])
        .await
        .assert_redirect();

    mail.queued::<ResetPasswordEmail>()[0].mailable().clone()
}

#[laravel::test]
async fn the_forgot_password_page_renders(app: Application) {
    app.get("/forgot-password")
        .await
        .assert_ok()
        .assert_inertia()
        .component("PasswordResetLinks/Create");
}

#[laravel::test]
async fn signed_in_users_have_no_use_for_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let home = route!(organizations::index)?;

    app.get("/forgot-password")
        .acting_as(&user)
        .await
        .assert_redirect_to(&home);
    app.post("/forgot-password")
        .acting_as(&user)
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect_to(&home);

    Ok(())
}

#[laravel::test]
async fn users_ask_for_a_reset_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;

    app.post("/forgot-password")
        .form([("email", "not-an-address")])
        .await
        .assert_invalid(&["email"]);

    app.post("/forgot-password")
        .form([("email", "Taylor@Example.com")])
        .from("/forgot-password")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("PasswordResetLinks/Create")
        .flash("notice", Notice::ResetLinkSent);

    mail.assert_queued_where::<ResetPasswordEmail>(|queued| {
        queued.has_to(&user.email) && queued.mailable().url.contains("/reset-password/")
    });
    assert_eq!(mail.queued::<ResetPasswordEmail>().len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_answer_does_not_tell_who_has_an_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;

    // An address that isn't the one its account signs in with gets nothing either.
    create!(UserEmail {
        user: &user,
        email: "taylor@work.example",
        verified_at: laravel::now(),
    })
    .await?;

    for unknown in ["nobody@example.com", "taylor@work.example"] {
        app.post("/forgot-password")
            .form([("email", unknown)])
            .from("/forgot-password")
            .follow_redirects()
            .await
            .assert_ok()
            .assert_inertia()
            .component("PasswordResetLinks/Create")
            .flash("notice", Notice::ResetLinkSent);
    }

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_address_is_sent_only_so_many_links_an_hour(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    create!(User::factory() { email: "taylor@example.com" }).await?;

    // A minute apart, as no link is sent within a minute of another.
    for _ in 0..5 {
        app.post("/forgot-password")
            .form([("email", "taylor@example.com")])
            .from("/forgot-password")
            .follow_redirects()
            .await
            .assert_ok()
            .assert_inertia()
            .flash("notice", Notice::ResetLinkSent);
        app.travel(61.seconds());
    }

    let links = mail.queued::<ResetPasswordEmail>();

    assert_eq!(links.len(), 3);

    // The last one is still good, which another would have made void.
    app.get(&links[2].mailable().url)
        .await
        .assert_ok()
        .assert_inertia()
        .component("PasswordResets/Create");

    Ok(())
}

#[laravel::test]
async fn a_reset_link_opens_the_form(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let link = reset_link(&app, &user.email).await;

    app.get(&link.url)
        .await
        .assert_ok()
        .assert_inertia()
        .component("PasswordResets/Create")
        .equals("token", link.token.as_str())
        .equals("email", "taylor@example.com");

    Ok(())
}

#[laravel::test]
async fn a_link_that_is_not_good_any_more_sends_the_user_to_ask_for_another(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "taylor@example.com" }).await?;
    let link = reset_link(&app, &user.email).await;
    let forgot = route!(password_reset_links::create)?;

    // Made up, for another address, then too old.
    app.get("/reset-password/made-up?email=taylor@example.com")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("PasswordResetLinks/Create")
        .flash("notice", Notice::ResetLinkInvalid);
    app.get(format!("/reset-password/{}?email=abigail@example.com", link.token))
        .await
        .assert_redirect_to(&forgot);
    app.get(format!("/reset-password/{}", link.token))
        .await
        .assert_redirect_to(&forgot);

    app.travel(61.minutes());

    app.get(&link.url).await.assert_redirect_to(&forgot);
    app.post("/reset-password")
        .form([
            ("token", link.token.as_str()),
            ("email", "taylor@example.com"),
            ("password", "correct horse battery"),
        ])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn users_choose_a_new_password(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().without_two_factor() { email: "taylor@example.com" }).await?;
    let link = reset_link(&app, &user.email).await;
    let mail = mail::fake();
    let reset = |token: &str, email: &str, password: &str| {
        app.post("/reset-password").form([
            ("token", token.to_owned()),
            ("email", email.to_owned()),
            ("password", password.to_owned()),
        ])
    };

    // Not with a password that is too short, a token that was made up, or for another account.
    reset(&link.token, "taylor@example.com", "short")
        .await
        .assert_invalid(&["password"]);
    reset("made-up", "taylor@example.com", "correct horse battery")
        .await
        .assert_invalid(&["email"]);
    reset(&link.token, "abigail@example.com", "correct horse battery")
        .await
        .assert_invalid(&["email"]);

    mail.assert_nothing_sent();

    // They are signed in, and start where anyone who has just signed in does.
    reset(&link.token, "Taylor@Example.com", "correct horse battery")
        .follow_redirects()
        .await
        .assert_ok()
        .assert_authenticated_as(&user)
        .assert_inertia()
        .component("Applications/Index")
        .flash("notice", Notice::PasswordReset);

    // The account is told, and how to take it back if the change isn't theirs.
    mail.assert_queued_where::<PasswordChanged>(|queued| {
        queued.has_to("taylor@example.com")
            && queued.mailable().url == route!(password_reset_links::create).unwrap()
            && queued.html().is_some_and(|html| html.contains("/forgot-password"))
    });

    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "password")])
        .await
        .assert_invalid(&["email"]);
    app.post("/signin")
        .form([("email", "taylor@example.com"), ("password", "correct horse battery")])
        .await
        .assert_redirect()
        .assert_authenticated_as(&user);

    // A link serves once.
    reset(&link.token, "taylor@example.com", "another correct horse")
        .await
        .assert_invalid(&["email"]);
    app.get(&link.url)
        .await
        .assert_redirect_to_route(password_reset_links::create, ());

    Ok(())
}

#[laravel::test]
async fn resetting_a_password_confirms_the_address_the_link_was_sent_to(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "taylor@example.com" }).await?;
    let acme = create!(Organization::factory() { name: "Acme" }).await?;

    create!(OrganizationInvitation::factory() { organization: &acme, email: "taylor@example.com" }).await?;

    let link = reset_link(&app, &user.email).await;
    let _mail = mail::fake();

    // An organization's invitation waits for them, which they start on.
    app.post("/reset-password")
        .form([
            ("token", link.token.as_str()),
            ("email", "taylor@example.com"),
            ("password", "correct horse battery"),
        ])
        .await
        .assert_redirect_to_route(organizations::index, ());

    assert!(user.fresh().await?.expect("the user exists").has_verified_email());

    // Which they can answer now, but haven't yet.
    app.assert_database_count("organization_memberships", 0).await;
    app.assert_database_has("organization_invitations", json!({ "organization_id": acme.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn resetting_a_password_is_throttled(app: Application) {
    let reset = || {
        app.post("/reset-password").form([
            ("token", "made-up"),
            ("email", "taylor@example.com"),
            ("password", "correct horse battery"),
        ])
    };

    for _ in 0..6 {
        reset().await.assert_invalid(&["email"]);
    }

    reset().await.assert_too_many_requests();
}
