use std::path::Path;

use app::language::Language;
use app::mail::{AccessTokenCreated, Day, InvitedToOrganization, Moment, PasswordChanged};
use app::models::{Locale, Organization, User};
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

/// Each language of the server has its texts, and the interface is translated into it too.
#[laravel::test]
async fn every_language_has_its_translations(_app: Application) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    for locale in Locale::ALL.map(Locale::code) {
        assert!(root.join(format!("lang/{locale}.json")).exists(), "{locale}");
        assert!(
            root.join(format!("resources/js/locales/{locale}/messages.po")).exists(),
            "{locale}"
        );
    }
}

#[laravel::test]
async fn guests_read_the_language_their_browser_prefers(app: Application) {
    app.get("/signin").await.assert_see_html(r#"<html lang="en-GB""#);

    for (languages, locale) in [
        ("fr", "fr"),
        ("fr-CA,en;q=0.5", "fr"),
        ("de,fr;q=0.8,en;q=0.5", "fr"),
        ("de,en-GB;q=0.8,fr;q=0.5", "en-GB"),
        ("en-US,en;q=0.9", "en-GB"),
        ("de", "en-GB"),
        ("*", "en-GB"),
        ("nonsense;;", "en-GB"),
    ] {
        app.get("/signin")
            .header("accept-language", languages)
            .await
            .assert_ok()
            .assert_see_html(&format!(r#"<html lang="{locale}""#));
    }
}

#[laravel::test]
async fn users_read_the_language_they_chose(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { locale: Locale::Fr }).await?;

    app.get("/profile")
        .acting_as(&user)
        .header("accept-language", "en-GB")
        .await
        .assert_ok()
        .assert_see_html(r#"<html lang="fr""#)
        .assert_inertia()
        .equals("locale", "fr");

    Ok(())
}

#[laravel::test]
async fn users_start_with_the_language_of_their_browser(app: Application) -> laravel::Result<()> {
    for (email, languages, locale) in [
        ("camille@example.com", "fr-FR,en;q=0.5", Locale::Fr),
        ("taylor@example.com", "de", Locale::EnGb),
    ] {
        app.post("/signup")
            .header("accept-language", languages)
            .form([("email", email), ("password", "correct horse")])
            .await
            .assert_redirect();
        app.post("/signout").await;

        let user = User::first_where(User::email.eq(email)).await?.expect("they signed up");
        assert_eq!(user.locale, locale, "{languages}");
    }

    Ok(())
}

#[laravel::test]
async fn users_change_their_language(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.put("/profile/locale")
        .acting_as(&user)
        .form([("locale", "fr")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Profile/Show")
        // Written once the language has changed, for the page that is in the new one.
        .flash(
            "notice",
            json!({ "message": "Votre langue a été changée.", "is_refusal": false }),
        );

    assert_eq!(user.fresh().await?.expect("the user").locale, Locale::Fr);

    app.put("/profile/locale")
        .acting_as(&user)
        .form([("locale", "de")])
        .await
        .assert_invalid(&["locale"]);
    assert_eq!(user.fresh().await?.expect("the user").locale, Locale::Fr);

    Ok(())
}

/// The browser only holds the language of the page it loaded.
#[laravel::test]
async fn a_page_in_another_language_is_loaded_afresh(app: Application) -> laravel::Result<()> {
    let english = User::factory().create().await?;
    let french = create!(User::factory() { locale: Locale::Fr }).await?;
    let visit = async |user, version: &str| {
        app.get("/profile")
            .acting_as(user)
            .header("x-inertia", "true")
            .header("x-inertia-version", version)
            .await
    };
    // What the page of the browser is out of date with.
    let outdated = visit(&english, "none").await;
    let version = outdated.header("x-inertia-version").expect("the version is told");

    visit(&english, version).await.assert_ok();
    visit(&french, version).await.assert_status(409);

    Ok(())
}

/// The browser writes them with `Intl`, which these are the words of.
#[laravel::test]
async fn numbers_and_lists_are_written_as_the_browser_writes_them(_app: Application) {
    let written = |number: f64| Language::current().number(number);

    assert_eq!(written(-1_234_567.125), "-1,234,567.125");
    assert_eq!(written(-0.0001), "0");
    assert_eq!(written(9_007_199_254_740_991.0), "9,007,199,254,740,991");
    assert_eq!(Language::current().list(&["one"]), "one");
    assert_eq!(Language::current().list(&["one", "two", "three"]), "one, two and three");
}

#[laravel::test]
async fn an_email_is_written_in_the_language_of_its_recipient(_app: Application) -> laravel::Result<()> {
    let at: Timestamp = "2026-09-05T09:05:00Z".parse().expect("a timestamp");
    let english = User::factory().create().await?;
    let french = create!(User::factory() { locale: Locale::Fr }).await?;
    let mail = mail::fake();

    for user in [&english, &french] {
        let changed = PasswordChanged {
            changed_at: Moment(at),
            url: "https://example.com".to_owned(),
        };
        mail::to(user).queue(changed).await?;
    }

    for (user, language, date) in [
        (&english, r#"lang="en-GB""#, "5 September 2026"),
        (&french, r#"lang="fr""#, "5 septembre 2026"),
    ] {
        mail.assert_queued_where::<PasswordChanged>(|queued| {
            let html = queued.html().unwrap_or_default();

            queued.has_to(&user.email) && html.contains(language) && html.contains(date)
        });
    }

    // A day is, as a moment is.
    let until: Timestamp = "2026-10-07T00:00:00Z".parse().expect("a timestamp");

    for user in [&english, &french] {
        let created = AccessTokenCreated {
            name: "Back office export".to_owned(),
            created_at: Moment(at),
            expires_on: Day(until),
            url: "https://example.com".to_owned(),
        };
        mail::to(user).queue(created).await?;
    }

    for (user, day) in [(&english, "7 October 2026"), (&french, "7 octobre 2026")] {
        mail.assert_queued_where::<AccessTokenCreated>(|queued| {
            queued.has_to(&user.email) && queued.html().unwrap_or_default().contains(day)
        });
    }

    Ok(())
}

/// Whoever asks for the link isn't signed in, and may be on somebody else's browser.
#[laravel::test]
async fn a_reset_link_is_sent_in_the_language_of_its_user(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().without_two_factor() { locale: Locale::Fr }).await?;
    let mail = mail::fake();

    app.post("/forgot-password")
        .header("accept-language", "en-GB")
        .form([("email", &user.email)])
        .await
        .assert_redirect();

    mail.assert_queued_where::<ResetPasswordEmail>(|queued| queued.html().unwrap_or_default().contains(r#"lang="fr""#));

    // It signs them in, on a page that is in their language too, and so is what it says.
    let link = mail.queued::<ResetPasswordEmail>()[0].mailable().clone();
    app.post("/reset-password")
        .header("accept-language", "en-GB")
        .form([
            ("token", link.token.as_str()),
            ("email", user.email.as_str()),
            ("password", "correct horse battery"),
        ])
        .follow_redirects()
        .await
        .assert_see_html(r#"<html lang="fr""#)
        .assert_see("Votre mot de passe a été réinitialisé.");

    Ok(())
}

#[laravel::test]
async fn an_invitation_is_in_the_language_of_the_account_it_is_for(app: Application) -> laravel::Result<()> {
    let inviter = User::factory().create().await?;
    let organization = Organization::factory().with_member(&inviter).create().await?;
    create!(User::factory() { email: "camille@example.com", locale: Locale::Fr }).await?;
    let mail = mail::fake();

    for email in ["camille@example.com", "nobody@example.com"] {
        app.post(format!("/organizations/{}/memberships", organization.id))
            .acting_as(&inviter)
            .header("accept-language", "fr")
            .form([("email", email)])
            .await
            .assert_redirect();
    }

    // Nothing is known of somebody without an account: they are written to as the inviter reads.
    for (email, language) in [
        ("camille@example.com", r#"lang="fr""#),
        ("nobody@example.com", r#"lang="en-GB""#),
    ] {
        mail.assert_queued_where::<InvitedToOrganization>(|queued| {
            queued.has_to(email) && queued.html().unwrap_or_default().contains(language)
        });
    }

    Ok(())
}
