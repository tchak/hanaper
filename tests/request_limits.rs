use app::models::{Organization, Repository, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

use support::PAGE;

#[laravel::test]
async fn a_request_takes_no_more_than_a_form_needs(app: Application) {
    let long = "a".repeat(65 * 1024);

    app.post("/signin").form([("email", &long)]).await.assert_status(413);

    // A form that comes with files is held to a limit of its own.
    app.post("/signin")
        .attach("file", Attachment::from_data(long.clone(), "file.txt"))
        .await
        .assert_status(413);

    app.post("/signin")
        .json(json!({ "email": long }))
        .await
        .assert_status(413);
}

#[laravel::test]
async fn a_node_takes_as_much_as_its_options_do(app: Application) -> laravel::Result<()> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository = create!(Repository::factory().with_page() { organization: &organization }).await?;
    let nodes = format!("/repositories/{}/nodes?parent={PAGE}", repository.id);

    let choice = |length: usize| {
        let options: Vec<_> = (0..100)
            .map(|number| format!("{number:03}{}", "é".repeat(length)))
            .map(|text| json!({ "label": text, "value": text }))
            .collect();

        json!({ "kind": "choice", "label": "Commune", "options": options })
    };

    // More than the limit of the other requests.
    let long = choice(190);
    assert!(long.to_string().len() > 64 * 1024);

    app.post(&nodes).acting_as(&manager).json(long).await.assert_redirect();

    // As much as a form holds in all, which what its options fill in counts in: what is too long
    // is told by field.
    let longer = choice(2_000);
    assert!(longer.to_string().len() > 256 * 1024);

    app.post(&nodes)
        .acting_as(&manager)
        .json(longer)
        .await
        .assert_invalid(&["options.0.label"]);

    app.post(&nodes)
        .acting_as(&manager)
        .json(choice(6_000))
        .await
        .assert_status(413);

    Ok(())
}

#[laravel::test]
async fn an_answer_takes_as_much_as_its_field_does(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let repository = Repository::factory().with_form().create().await?;
    let application = app::models::Application::start(&repository, &owner).await?;
    let name = support::labelled(&application.schema().await?, "Name");

    let write = async |length: usize| {
        app.put(format!("/applications/{}/answers/{name}", application.id))
            .acting_as(&owner)
            .header("accept", "application/json")
            .json(json!({ "value": "é".repeat(length), "sequence": 0 }))
            .await
    };

    write(100_000).await.assert_no_content();
    write(100_001).await.assert_unprocessable();

    Ok(())
}
