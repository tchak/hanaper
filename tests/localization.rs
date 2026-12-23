use app::language::Language;
use app::mail::{Moment, PasswordChanged};
use laravel::mail;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn french() -> Application {
    app::testing::configure().with_env("APP_LOCALE", "fr").create()
}

#[laravel::test]
async fn pages_are_in_the_source_language_when_the_browser_prefers_none_there_is(app: Application) {
    app.get("/signin").await.assert_see_html(r#"<html lang="en-GB""#);

    for languages in ["de", "en-US,en;q=0.9", "fr-FR, *;q=0.1", "*", "nonsense;;"] {
        app.get("/signin")
            .header("accept-language", languages)
            .await
            .assert_ok()
            .assert_see_html(r#"<html lang="en-GB""#);
    }
}

#[laravel::test(app = french)]
async fn pages_are_in_the_language_the_browser_prefers(app: Application) {
    app.get("/signin").await.assert_see_html(r#"<html lang="fr""#);
    app.get("/signin")
        .header("accept-language", "fr-CA,en;q=0.5")
        .await
        .assert_see_html(r#"<html lang="fr""#);
    app.get("/signin")
        .header("accept-language", "de,en-GB;q=0.8,fr;q=0.5")
        .await
        .assert_see_html(r#"<html lang="en-GB""#);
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
async fn an_email_is_written_in_its_own_language(_app: Application) -> laravel::Result<()> {
    let at: Timestamp = "2026-09-05T09:05:00Z".parse().expect("a timestamp");
    let changed = || PasswordChanged {
        changed_at: Moment(at),
        url: "https://example.com".to_owned(),
    };
    let mail = mail::fake();

    mail::to("taylor@example.com").queue(changed()).await?;
    mail::to("camille@example.com").locale("fr").queue(changed()).await?;

    for (address, language, date) in [
        ("taylor@example.com", r#"lang="en-GB""#, "5 September 2026 at 09:05 UTC"),
        ("camille@example.com", r#"lang="fr""#, "5 septembre 2026 at 09:05 UTC"),
    ] {
        mail.assert_queued_where::<PasswordChanged>(|queued| {
            let html = queued.html().unwrap_or_default();

            queued.has_to(address) && html.contains(language) && html.contains(date)
        });
    }

    Ok(())
}
