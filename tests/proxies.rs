use laravel::testing::prelude::*;

fn behind_a_proxy() -> Application {
    app::testing::configure().with_env("TRUSTED_PROXIES", "*").create()
}

/// Asks for as many links as an address can, each time for another client of the proxy, then once more.
async fn ask_for_links(app: &Application) -> laravel::testing::TestResponse {
    for client in 1..=6 {
        ask_as(app, client).await.assert_redirect();
    }

    ask_as(app, 7).await
}

async fn ask_as(app: &Application, client: u8) -> laravel::testing::TestResponse {
    app.post("/forgot-password")
        .header("x-forwarded-for", format!("203.0.113.{client}"))
        .form([("email", "taylor@example.com")])
        .await
}

#[laravel::test(app = behind_a_proxy)]
async fn guests_behind_a_trusted_proxy_are_told_apart(app: Application) {
    ask_for_links(&app).await.assert_redirect();
}

#[laravel::test]
async fn nobody_passes_for_another_without_one(app: Application) {
    ask_for_links(&app).await.assert_too_many_requests();
}
