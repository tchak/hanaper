use laravel::testing::prelude::*;

fn france() -> Application {
    app::testing::configure().with_env("APP_THEME", "france").create()
}

#[laravel::test]
async fn pages_use_the_default_theme(app: Application) {
    app.get("/signin")
        .await
        .assert_ok()
        .assert_see_html(r#"data-theme="default""#);
}

#[laravel::test(app = france)]
async fn pages_use_the_configured_theme(app: Application) {
    app.get("/signin")
        .await
        .assert_ok()
        .assert_see_html(r#"data-theme="france""#);
}
