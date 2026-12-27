use app::models::schema::Cells;
use app::models::schema::NodeId;
use app::models::{self, ImportedOption, OptionSet, Organization, Repository, TeamMembership, User, UserAgent};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

use support::{PAGE, on_page};

struct Fixture {
    application: models::Application,
    owner: User,
    /// A choice whose options an option set keeps: `Town 1` to `Town 101`.
    town: NodeId,
}

async fn fixture(app: &Application, audience: &str) -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let mut repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;
    let options: Vec<ImportedOption> = (1..=101)
        .map(|number| ImportedOption {
            label: format!("Town {number}"),
            value: None,
            cells: Cells::default(),
        })
        .collect();
    let towns = OptionSet::import(&repository, &options, Vec::new()).await?;

    app.post(format!("/repositories/{}/nodes?parent={PAGE}", repository.id))
        .acting_as(&manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": towns.id, "audience": audience }))
        .await
        .assert_redirect();

    let draft = repository.draft_revision().first_or_fail().await?;
    let town = on_page(&draft.schema)[0].id.clone();

    repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    let owner = User::factory().create().await?;
    let application = models::Application::start(&repository, &owner).await?;

    Ok(Fixture {
        application,
        owner,
        town,
    })
}

fn options_of(fixture: &Fixture, query: &str) -> String {
    format!(
        "/applications/{}/fields/{}/options?{query}",
        fixture.application.id, fixture.town
    )
}

fn labels(body: &Value) -> Vec<&str> {
    body["options"]
        .as_array()
        .expect("the options")
        .iter()
        .map(|option| option["label"].as_str().expect("a label"))
        .collect()
}

#[laravel::test]
async fn an_applicant_searches_the_options_an_option_set_keeps(app: Application) -> laravel::Result<()> {
    let fixture = fixture(&app, "everyone").await?;

    let response = app
        .get(options_of(&fixture, "search=town%2010"))
        .acting_as(&fixture.owner)
        .await;
    response.assert_ok();
    let found: Value = response.json();

    // Those whose label starts with what is typed come first.
    assert_eq!(found["total"], 3);
    assert_eq!(labels(&found), ["Town 10", "Town 100", "Town 101"]);

    let response = app.get(options_of(&fixture, "search=")).acting_as(&fixture.owner).await;
    let all: Value = response.json();
    assert_eq!(all["total"], 101);

    // Then told what the ones that are picked are called.
    let id = all["options"][1]["id"].as_str().expect("an id");
    let response = app
        .get(options_of(&fixture, &format!("ids[]={id}")))
        .acting_as(&fixture.owner)
        .await;
    assert_eq!(labels(&response.json()), ["Town 2"]);

    Ok(())
}

#[laravel::test]
async fn only_the_owners_search_the_options_of_the_fields_for_everyone(app: Application) -> laravel::Result<()> {
    let fixture = fixture(&app, "everyone").await?;
    let stranger = User::factory().create().await?;

    app.get(options_of(&fixture, "search=town"))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    let for_reviewers = self::fixture(&app, "reviewers").await?;
    app.get(options_of(&for_reviewers, "search=town"))
        .acting_as(&for_reviewers.owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_reviewer_searches_the_options_of_the_form_they_correct(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture(&app, "everyone").await?;
    fixture
        .application
        .submit(&fixture.owner, &UserAgent::new("Firefox"))
        .await?;
    let reviewer = User::factory().create().await?;
    let team = fixture.application.team().first_or_fail().await?;
    create!(TeamMembership {
        team: &team,
        user: &reviewer
    })
    .await?;
    let repository = fixture.application.repository().first_or_fail().await?;
    let options = format!(
        "/repositories/{}/applications/{}/correction/fields/{}/options?search=town%2010",
        repository.id, fixture.application.id, fixture.town
    );

    let response = app.get(&options).acting_as(&reviewer).await;
    response.assert_ok();
    assert_eq!(labels(&response.json()), ["Town 10", "Town 100", "Town 101"]);

    app.get(&options).acting_as(&fixture.owner).await.assert_not_found();

    Ok(())
}

/// Submits the application of the fixture, and has the user review it with its team.
async fn reviewed_by(fixture: &mut Fixture, reviewer: &User) -> laravel::Result<Repository> {
    fixture
        .application
        .submit(&fixture.owner, &UserAgent::new("Firefox"))
        .await?;
    let team = fixture.application.team().first_or_fail().await?;
    create!(TeamMembership {
        team: &team,
        user: reviewer
    })
    .await?;

    fixture.application.repository().first_or_fail().await
}

fn assessed_options(repository: &Repository, application: &models::Application, field: &NodeId) -> String {
    format!(
        "/repositories/{}/applications/{}/assessment/fields/{field}/options?search=town%2010",
        repository.id, application.id
    )
}

#[laravel::test]
async fn a_reviewer_searches_the_options_of_a_choice_that_is_theirs_to_answer(app: Application) -> laravel::Result<()> {
    let reviewer = User::factory().create().await?;
    let mut theirs = fixture(&app, "reviewers").await?;
    let repository = reviewed_by(&mut theirs, &reviewer).await?;
    let options = assessed_options(&repository, &theirs.application, &theirs.town);

    let response = app.get(&options).acting_as(&reviewer).await;
    response.assert_ok();
    assert_eq!(labels(&response.json()), ["Town 10", "Town 100", "Town 101"]);

    // Its owner has no say in what the reviewers answer.
    app.get(&options).acting_as(&theirs.owner).await.assert_not_found();

    // A choice for everyone is the owner's to answer, and theirs to correct.
    let mut for_everyone = fixture(&app, "everyone").await?;
    let other = reviewed_by(&mut for_everyone, &reviewer).await?;

    app.get(assessed_options(&other, &for_everyone.application, &for_everyone.town))
        .acting_as(&reviewer)
        .await
        .assert_not_found();

    // Nor is an application reached through another repository, even one they review, to be
    // assessed or corrected.
    app.get(assessed_options(&other, &theirs.application, &theirs.town))
        .acting_as(&reviewer)
        .await
        .assert_not_found();
    app.get(format!(
        "/repositories/{}/applications/{}/correction/fields/{}/options",
        repository.id, for_everyone.application.id, for_everyone.town
    ))
    .acting_as(&reviewer)
    .await
    .assert_not_found();

    Ok(())
}
