use app::models::{Organization, Repository, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

use support::{PAGE, on_page};

#[laravel::test]
async fn a_text_is_stored_without_its_null_characters(app: Application) -> laravel::Result<()> {
    let user = User::factory().creator().create().await?;

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "Ac\0me"), ("description", "Anvils\0 and rockets.")])
        .await
        .assert_redirect();

    let organization = Organization::query().first_or_fail().await?;

    assert_eq!(organization.name, "Acme");
    assert_eq!(organization.description.as_deref(), Some("Anvils and rockets."));

    app.post("/organizations")
        .acting_as(&user)
        .form([("name", "\0 \0")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn json_is_stored_without_its_null_characters(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory().with_page() { organization: &organization }).await?;

    app.post(format!("/repositories/{}/nodes?parent={PAGE}", repository.id))
        .acting_as(&manager)
        .json(json!({
            "kind": "choice",
            "label": "Sta\0tus",
            "options": [{ "label": "Sin\0gle" }],
            "condition": ["in", null, "b3\0k9m"],
        }))
        .await
        .assert_redirect();

    let schema = repository.draft_revision().first_or_fail().await?.schema;
    let status = &on_page(&schema)[0].attributes;
    let options = status.kind.inline_options().expect("the choice lists its options");

    assert_eq!(status.label, "Status");
    assert_eq!(options[0].option.label, "Single");
    assert_eq!(json!(status.condition), json!(["in", null, "b3k9m"]));

    Ok(())
}

#[laravel::test]
async fn a_path_with_a_null_character_leads_nowhere(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/start/grants%00").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_password_keeps_its_null_characters(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let credentials = |password: &str| json!({ "email": "taylor@example.com", "password": password });

    app.post("/signup")
        .json(credentials("correct\0 horse"))
        .await
        .assert_redirect();

    app.post("/signin")
        .json(credentials("correct horse"))
        .await
        .assert_invalid(&["email"])
        .assert_guest();
    app.post("/signin")
        .json(credentials("correct\0 horse"))
        .await
        .assert_redirect()
        .assert_authenticated();

    Ok(())
}
