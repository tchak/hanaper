use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_welcome_page(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome")
        .equals("auth.user", ());
}

#[laravel::test]
async fn users_see_the_welcome_page_as_themselves(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Welcome")
        .equals("auth.user.email", user.email.as_str());

    Ok(())
}
