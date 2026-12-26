use std::collections::HashSet;

use app::http::Notice;
use app::http::handlers::repositories::{self, schema};
use app::models::schema::{Cells, Node, NodeId, OptionId, SetVersion};
use app::models::{ImportedOption, OptionSet, Organization, Repository, User, UserAgent};
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support;

use support::{PAGE, on_page};

struct Fixture {
    manager: User,
    repository: Repository,
}

/// A draft repository of an organization that `manager` belongs to.
async fn fixture() -> laravel::Result<Fixture> {
    let manager = User::factory().create().await?;
    let organization = Organization::factory().with_member(&manager).create().await?;
    let repository =
        create!(Repository::factory().with_reviewers().with_page() { organization: &organization }).await?;

    Ok(Fixture { manager, repository })
}

async fn publish(fixture: &mut Fixture) -> laravel::Result<()> {
    fixture
        .repository
        .publish(&fixture.manager, &UserAgent::new("Firefox"))
        .await
}

fn nodes(repository: &Repository) -> String {
    format!("/repositories/{}/nodes", repository.id)
}

/// Where a node is added first on the page.
fn on_the_page(repository: &Repository) -> String {
    format!("{}?parent={PAGE}", nodes(repository))
}

/// The node, as a form that opened it after so many changes to it saves it.
fn node_seen(repository: &Repository, id: &NodeId, edits: u32) -> String {
    format!("{}/{id}?edits={edits}", nodes(repository))
}

async fn first_node(repository: &Repository) -> laravel::Result<Node> {
    let draft = repository.draft_revision().first_or_fail().await?;

    Ok(on_page(&draft.schema)[0].clone())
}

/// An import of the options, each a label and the value it has, if any.
async fn import(repository: &Repository, options: &[(&str, Option<&str>)]) -> laravel::Result<OptionSet> {
    let options: Vec<ImportedOption> = options
        .iter()
        .map(|(label, value)| ImportedOption {
            label: (*label).to_owned(),
            value: value.map(str::to_owned),
            cells: Cells::default(),
        })
        .collect();

    OptionSet::import(repository, &options, Vec::new()).await
}

/// An import of so many options, which no other import of the kind shares: `Town 1`, `Town 2`…
async fn import_of(repository: &Repository, kind: &str, count: usize) -> laravel::Result<OptionSet> {
    let labels: Vec<String> = (1..=count).map(|number| format!("{kind} {number}")).collect();
    let options: Vec<(&str, Option<&str>)> = labels.iter().map(|label| (label.as_str(), None)).collect();

    import(repository, &options).await
}

/// Adds a choice through the application, and gives its id.
async fn add_choice(app: &Application, fixture: &Fixture, choice: serde_json::Value) -> laravel::Result<NodeId> {
    let mut node = json!({ "kind": "choice", "label": "Country" });
    node.as_object_mut()
        .expect("a node")
        .extend(choice.as_object().expect("what the choice is given").clone());

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(node)
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    Ok(first_node(&fixture.repository).await?.id)
}

/// The option set the choice names.
fn set_of(node: &Node) -> Uuid {
    named_by(node).option_set_id
}

/// The option set a choice names, and the version of its options it goes by.
fn named_by(node: &Node) -> SetVersion {
    node.attributes
        .kind
        .option_set()
        .expect("a choice whose options an option set keeps")
}

/// The version of the options of its option set that the first node of the draft goes by.
async fn version_of(repository: &Repository) -> laravel::Result<i32> {
    Ok(named_by(&first_node(repository).await?).version)
}

/// The options of a choice as `(id, label, value)`, wherever they are kept.
async fn options_of(node: &Node) -> laravel::Result<Vec<(String, String, Option<String>)>> {
    let options = OptionSet::options_of(node.attributes.kind.options().expect("a choice")).await?;

    Ok(options
        .into_iter()
        .map(|option| (option.id.as_str().to_owned(), option.label, option.value))
        .collect())
}

fn labels(options: &[(String, String, Option<String>)]) -> Vec<(&str, Option<&str>)> {
    options
        .iter()
        .map(|(_, label, value)| (label.as_str(), value.as_deref()))
        .collect()
}

#[laravel::test]
async fn a_choice_lists_the_options_of_a_short_import_itself(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let countries = import(&fixture.repository, &[("France", Some("fr")), ("Spain", None)]).await?;

    add_choice(&app, &fixture, json!({ "import": countries.id })).await?;

    let country = first_node(&fixture.repository).await?;
    let options = options_of(&country).await?;

    assert!(country.attributes.kind.inline_options().is_some());
    assert_eq!(labels(&options), [("France", Some("fr")), ("Spain", None)]);
    assert!(options.iter().all(|(id, ..)| !id.is_empty()));
    app.assert_model_missing(&countries).await;

    Ok(())
}

#[laravel::test]
async fn a_cell_names_an_option_of_a_set_by_its_value_or_else_its_label(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns: Vec<String> = (1..=100).map(|number| format!("Town {number}")).collect();
    // The second is called what the first is worth.
    let mut themes = vec![("Air", Some("sky")), ("sky", None), ("Sea", None)];
    themes.extend(towns.iter().map(|town| (town.as_str(), None)));
    let themes = import(&fixture.repository, &themes).await?;
    add_choice(&app, &fixture, json!({ "import": themes.id })).await?;

    let theme = first_node(&fixture.repository).await?;
    let kept = theme.attributes.kind.options().expect("a choice");
    assert!(theme.attributes.kind.option_set().is_some());
    let named = async |cell: &str| {
        let option = OptionSet::named_by(kept, cell).await?;

        Ok::<_, laravel::Error>(option.map(|option| option.label))
    };

    assert_eq!(named("sky").await?.as_deref(), Some("Air"));
    assert_eq!(named(" Sea ").await?.as_deref(), Some("Sea"));
    // As it is written, and not by its id.
    assert_eq!(named("sea").await?, None);
    assert_eq!(named("Fire").await?, None);

    // Whoever writes such cells is told what the options they name are called.
    app.get(options(
        &fixture.repository,
        &theme.id,
        "named[]=Sea&named[]=sky&named[]=Fire",
    ))
    .acting_as(&fixture.manager)
    .await
    .assert_json_count_at("options", 3)
    .assert_json_path("options.0.label", "Air")
    .assert_json_path("options.0.value", "sky")
    .assert_json_path("options.1.label", "sky")
    .assert_json_path("options.2.label", "Sea");

    Ok(())
}

#[laravel::test]
async fn a_choice_leaves_a_long_import_to_an_option_set(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;

    add_choice(&app, &fixture, json!({ "import": towns.id })).await?;

    let town = first_node(&fixture.repository).await?;
    let options = options_of(&town).await?;
    let ids: HashSet<&str> = options.iter().map(|(id, ..)| id.as_str()).collect();

    assert_eq!(set_of(&town), towns.id);
    assert_eq!(options.len(), 101);
    assert_eq!(options[100].1, "Town 101");
    assert_eq!(ids.len(), 101);
    assert!(!ids.contains(""));
    assert!(OptionSet::find_or_fail(towns.id).await?.taken_at.is_some());

    Ok(())
}

#[laravel::test]
async fn an_option_set_takes_more_options_than_are_added_at_once(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 10_001).await?;

    add_choice(&app, &fixture, json!({ "import": towns.id })).await?;

    let options = options_of(&first_node(&fixture.repository).await?).await?;
    let ids: HashSet<&str> = options.iter().map(|(id, ..)| id.as_str()).collect();

    assert_eq!(options.len(), 10_001);
    assert_eq!(options[10_000].1, "Town 10001");
    assert_eq!(ids.len(), 10_001);

    Ok(())
}

#[laravel::test]
async fn an_import_that_replaces_options_keeps_those_it_matches(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let country = add_choice(
        &app,
        &fixture,
        json!({ "options": [
            { "label": "France", "value": "fr" },
            { "label": "Belgium", "value": "be" },
            { "label": "Spain" },
        ] }),
    )
    .await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    let [_, belgium, spain] = before.as_slice() else {
        panic!("the choice has three options");
    };

    // Belgium is known by its value under another label, and Spain by its label.
    let countries = import(
        &fixture.repository,
        &[("Italy", Some("it")), ("Belgique", Some("be")), ("Spain", Some("es"))],
    )
    .await?;

    app.put(node_seen(&fixture.repository, &country, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": countries.id }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let after = options_of(&first_node(&fixture.repository).await?).await?;

    assert_eq!(
        labels(&after),
        [("Italy", Some("it")), ("Belgique", Some("be")), ("Spain", Some("es"))]
    );
    assert_eq!(after[1].0, belgium.0);
    assert_eq!(after[2].0, spain.0);
    assert!(before.iter().all(|(id, ..)| *id != after[0].0));

    Ok(())
}

#[laravel::test]
async fn an_import_without_values_leaves_the_options_those_they_have(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let country = add_choice(
        &app,
        &fixture,
        json!({ "options": [{ "label": "France", "value": "fr" }, { "label": "Spain", "value": "es" }] }),
    )
    .await?;
    let countries = import(
        &fixture.repository,
        &[("Spain", None), ("Italy", None), ("France", None)],
    )
    .await?;

    app.put(node_seen(&fixture.repository, &country, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": countries.id, "import_mode": "replace" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let options = options_of(&first_node(&fixture.repository).await?).await?;

    assert_eq!(
        labels(&options),
        [("Spain", Some("es")), ("Italy", None), ("France", Some("fr"))]
    );

    Ok(())
}

#[laravel::test]
async fn an_import_that_adds_options_skips_those_the_choice_has(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let country = add_choice(
        &app,
        &fixture,
        json!({ "options": [{ "label": "France", "value": "fr" }, { "label": "Spain" }] }),
    )
    .await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;

    // France is there under its value, and Spain under its label: neither is changed.
    let countries = import(
        &fixture.repository,
        &[("Frankreich", Some("fr")), ("Spain", Some("es")), ("Italy", Some("it"))],
    )
    .await?;

    app.put(node_seen(&fixture.repository, &country, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": countries.id, "import_mode": "add" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let after = options_of(&first_node(&fixture.repository).await?).await?;

    assert_eq!(
        labels(&after),
        [("France", Some("fr")), ("Spain", None), ("Italy", Some("it"))]
    );
    assert_eq!(after[..2], before[..]);

    Ok(())
}

#[laravel::test]
async fn an_import_goes_by_the_options_its_form_lists(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let country = add_choice(&app, &fixture, json!({ "options": [{ "label": "France" }] })).await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    let countries = import(&fixture.repository, &[("Italy", None)]).await?;

    // The form renamed the option it had and adds the import to it, all at once.
    app.put(node_seen(&fixture.repository, &country, 0))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Country",
            "options": [{ "id": before[0].0, "label": "République française" }],
            "import": countries.id,
            "import_mode": "add",
        }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let after = options_of(&first_node(&fixture.repository).await?).await?;

    assert_eq!(labels(&after), [("République française", None), ("Italy", None)]);
    assert_eq!(after[0].0, before[0].0);

    Ok(())
}

#[laravel::test]
async fn an_import_takes_the_options_a_form_lists_once_they_are_checked(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let town = add_choice(&app, &fixture, json!({ "options": [{ "label": "Town 1" }] })).await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    let towns = import_of(&fixture.repository, "Town", 150).await?;

    // An option set would keep them as they are given: an id the choice never had, a label twice.
    for (listed, field) in [
        (json!([{ "id": "zzzzz", "label": "Town 1" }]), "node"),
        (
            json!([{ "id": before[0].0, "label": "Town 1" }, { "id": before[0].0, "label": "Town 2" }]),
            "node",
        ),
        (json!([{ "label": "Lyon" }, { "label": "Lyon" }]), "options"),
        (
            json!([{ "label": "Lyon", "value": "69" }, { "label": "Nice", "value": "69" }]),
            "options",
        ),
    ] {
        for mode in ["replace", "add"] {
            app.put(node_seen(&fixture.repository, &town, 0))
                .acting_as(&fixture.manager)
                .json(json!({
                    "kind": "choice",
                    "label": "Town",
                    "options": listed,
                    "import": towns.id,
                    "import_mode": mode,
                }))
                .await
                .assert_invalid(&[field]);
        }
    }

    assert_eq!(options_of(&first_node(&fixture.repository).await?).await?, before);

    // The option the choice has keeps its id in the set that takes it.
    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Town",
            "options": [{ "id": before[0].0, "label": "Town 1" }],
            "import": towns.id,
        }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let after = options_of(&first_node(&fixture.repository).await?).await?;

    assert_eq!(after.len(), 150);
    assert_eq!(after[0], before[0]);

    Ok(())
}

#[laravel::test]
async fn options_that_outgrow_their_schema_go_to_an_option_set_for_good(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let town = add_choice(
        &app,
        &fixture,
        json!({ "options": [{ "label": "Paris", "value": "75" }] }),
    )
    .await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    let towns = import_of(&fixture.repository, "Town", 100).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": towns.id, "import_mode": "add" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let node = first_node(&fixture.repository).await?;
    let options = options_of(&node).await?;

    assert_eq!(set_of(&node), towns.id);
    assert_eq!(options.len(), 101);
    assert_eq!(options[0], before[0]);

    // Fewer options than a schema lists stay where they are: Paris, which keeps its id, and Lyon.
    let fewer = import(&fixture.repository, &[("Lyon", Some("69")), ("Paris", Some("75"))]).await?;

    app.put(node_seen(&fixture.repository, &town, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": fewer.id }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let node = first_node(&fixture.repository).await?;
    let options = options_of(&node).await?;

    assert_eq!(set_of(&node), towns.id);
    assert_eq!(labels(&options), [("Lyon", Some("69")), ("Paris", Some("75"))]);
    assert_eq!(options[1].0, before[0].0);
    // The set was never published: it has the options of the import, and no others any longer.
    app.assert_model_missing(&fewer).await;
    app.assert_database_count("option_set_options", 2).await;

    // Nor can the choice list its options itself again.
    app.put(node_seen(&fixture.repository, &town, 2))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "options": [{ "label": "Paris" }] }))
        .await
        .assert_invalid(&["options"]);

    Ok(())
}

#[laravel::test]
async fn a_choice_keeps_its_option_set_when_it_is_told_of_no_options(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice_list", "label": "Towns" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let node = first_node(&fixture.repository).await?;

    assert_eq!(node.attributes.label, "Towns");
    assert_eq!(set_of(&node), towns.id);

    // Once published, the set is there for a choice that became a text to have back.
    publish(&mut fixture).await?;

    app.put(node_seen(&fixture.repository, &town, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Towns" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    app.assert_model_exists(&towns).await;

    app.put(node_seen(&fixture.repository, &town, 2))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice_list", "label": "Towns" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(set_of(&first_node(&fixture.repository).await?), towns.id);

    Ok(())
}

#[laravel::test]
async fn the_options_a_revision_was_published_with_are_left_as_they_were(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let published = first_node(&fixture.repository).await?;

    publish(&mut fixture).await?;

    // What is added to the options is written to another version of the set, which the draft
    // names, and which has rows of its own for those only.
    let villages = import_of(&fixture.repository, "Village", 2).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": villages.id, "import_mode": "add" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let node = first_node(&fixture.repository).await?;

    assert_eq!(set_of(&node), towns.id);
    assert_eq!((named_by(&published).version, named_by(&node).version), (1, 2));
    assert_eq!(options_of(&node).await?.len(), 103);
    assert_eq!(options_of(&node).await?[..101], options_of(&published).await?[..]);
    assert_eq!(options_of(&published).await?.len(), 101);
    app.assert_model_missing(&villages).await;
    app.assert_database_count("option_sets", 1).await;
    app.assert_database_count("option_set_options", 103).await;

    // That version is changed in place until it is published too.
    let hamlets = import_of(&fixture.repository, "Hamlet", 1).await?;

    app.put(node_seen(&fixture.repository, &town, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": hamlets.id, "import_mode": "add" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let node = first_node(&fixture.repository).await?;

    assert_eq!(named_by(&node).version, 2);
    assert_eq!(options_of(&node).await?.len(), 104);
    assert_eq!(options_of(&published).await?.len(), 101);

    publish(&mut fixture).await?;

    let ids = options_of(&node).await?;

    app.put(node_seen(&fixture.repository, &town, 2))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Town",
            "changed_options": [{ "id": ids[0].0, "label": "Paris" }],
            "removed_options": [ids[103].0],
        }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let draft = first_node(&fixture.repository).await?;

    assert_eq!(named_by(&draft).version, 3);
    assert_eq!(options_of(&draft).await?.len(), 103);
    assert_eq!(options_of(&draft).await?[0].1, "Paris");
    // Each revision goes on with the options it was published with.
    assert_eq!(options_of(&node).await?.len(), 104);
    assert_eq!(options_of(&node).await?[0].1, "Town 1");
    assert_eq!(options_of(&published).await?.len(), 101);
    // The option that changed has a row for each of its labels, and no other has more than one.
    app.assert_database_count("option_set_options", 105).await;

    Ok(())
}

#[laravel::test]
async fn a_draft_that_leaves_an_option_set_takes_back_what_it_changed_of_it(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let published = first_node(&fixture.repository).await?;
    let before = options_of(&published).await?;

    publish(&mut fixture).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Town",
            "changed_options": [{ "id": before[0].0, "label": "Paris" }],
            "removed_options": [before[1].0],
        }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(version_of(&fixture.repository).await?, 2);
    app.assert_database_count("option_set_options", 102).await;

    // A choice that becomes a text names no option set: what the draft wrote to this one goes.
    app.put(node_seen(&fixture.repository, &town, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Town" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let set = OptionSet::find_or_fail(towns.id).await?;

    assert_eq!((set.version, set.published_version), (1, 1));
    assert_eq!(options_of(&published).await?, before);
    app.assert_database_count("option_set_options", 101).await;

    // The choice has back the options it was published with, which change in a version again.
    app.put(node_seen(&fixture.repository, &town, 2))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "removed_options": [before[2].0] }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let node = first_node(&fixture.repository).await?;

    assert_eq!(named_by(&node).version, 2);
    assert_eq!(options_of(&node).await?.len(), 100);
    assert_eq!(options_of(&published).await?, before);

    Ok(())
}

#[laravel::test]
async fn an_option_set_goes_with_the_draft_that_named_it_unless_it_was_published(
    app: Application,
) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;

    publish(&mut fixture).await?;

    let villages = import_of(&fixture.repository, "Village", 101).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": villages.id }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    app.delete(format!("{}/{town}?children=remove&held=0", nodes(&fixture.repository)))
        .acting_as(&fixture.manager)
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    app.assert_model_exists(&towns).await;
    app.assert_model_missing(&villages).await;

    Ok(())
}

#[laravel::test]
async fn an_import_is_taken_once_and_by_its_own_repository(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let elsewhere = Repository::factory().create().await?;
    let theirs = import_of(&elsewhere, "Town", 3).await?;

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": theirs.id }))
        .await
        .assert_invalid(&["import"]);

    app.assert_model_exists(&theirs).await;

    let towns = import_of(&fixture.repository, "Town", 101).await?;
    add_choice(&app, &fixture, json!({ "import": towns.id })).await?;

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Other town", "import": towns.id }))
        .await
        .assert_invalid(&["import"]);

    Ok(())
}

#[laravel::test]
async fn an_import_stays_for_a_choice_whose_form_is_corrected(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": " ", "import": towns.id }))
        .await
        .assert_invalid(&["label"]);

    let towns = OptionSet::find_or_fail(towns.id).await?;

    assert!(towns.taken_at.is_none());
    assert!(towns.options().await?.iter().all(|option| option.id.is_unassigned()));

    Ok(())
}

fn options(repository: &Repository, id: &NodeId, query: &str) -> String {
    format!("{}/{id}/options?{query}", nodes(repository))
}

async fn node_labelled(repository: &Repository, label: &str) -> laravel::Result<Node> {
    let draft = repository.draft_revision().first_or_fail().await?;
    let node = on_page(&draft.schema)
        .iter()
        .find(|node| node.attributes.label == label);

    Ok(node.expect("a node of that label").clone())
}

#[laravel::test]
async fn managers_look_up_the_options_of_a_choice(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let mut towns: Vec<(String, Option<&str>)> = (1..=100).map(|number| (format!("Town {number}"), None)).collect();
    towns.extend([
        ("Saint-Orens".to_owned(), None),
        ("Orléans".to_owned(), Some("45234")),
        ("ORLY".to_owned(), None),
    ]);
    let towns: Vec<(&str, Option<&str>)> = towns.iter().map(|(label, value)| (label.as_str(), *value)).collect();
    let towns = import(&fixture.repository, &towns).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let saved = options_of(&first_node(&fixture.repository).await?).await?;

    // Neither accents nor capitals matter, and the labels that start with the text come first.
    app.get(options(&fixture.repository, &town, "search=orl"))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_exact_json(json!({
            "options": [
                { "id": saved[101].0, "label": "Orléans", "value": "45234" },
                { "id": saved[102].0, "label": "ORLY", "value": null },
            ],
            "total": 2,
            "per_page": 20,
        }));

    app.get(options(&fixture.repository, &town, "search=%20Or"))
        .acting_as(&fixture.manager)
        .await
        .assert_json_count_at("options", 3)
        .assert_json_path("options.0.label", "Orléans")
        .assert_json_path("options.1.label", "ORLY")
        .assert_json_path("options.2.label", "Saint-Orens");

    // What a pattern would take for any character is looked for as it is written.
    app.get(options(&fixture.repository, &town, "search=_r"))
        .acting_as(&fixture.manager)
        .await
        .assert_json_count_at("options", 0);

    // Without a text, the first options are found, and no more than a list shows.
    app.get(options(&fixture.repository, &town, ""))
        .acting_as(&fixture.manager)
        .await
        .assert_json_count_at("options", 20)
        .assert_json_path("options.0.label", "Town 1");

    let ids = format!("ids[]={}&ids[]={}&ids[]=nope", saved[102].0, saved[0].0);

    app.get(options(&fixture.repository, &town, &ids))
        .acting_as(&fixture.manager)
        .await
        .assert_json_count_at("options", 2)
        .assert_json_path("options.0.label", "Town 1")
        .assert_json_path("options.1.label", "ORLY");

    Ok(())
}

#[laravel::test]
async fn the_options_a_choice_lists_itself_are_looked_up_the_same_way(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let country = add_choice(
        &app,
        &fixture,
        json!({ "options": [{ "label": "Norway" }, { "label": "Österreich" }, { "label": "Oman" }] }),
    )
    .await?;
    let saved = options_of(&first_node(&fixture.repository).await?).await?;

    app.get(options(&fixture.repository, &country, "search=o"))
        .acting_as(&fixture.manager)
        .await
        .assert_json_count_at("options", 3)
        .assert_json_path("options.0.label", "Österreich")
        .assert_json_path("options.1.label", "Oman")
        .assert_json_path("options.2.label", "Norway");

    app.get(options(&fixture.repository, &country, &format!("ids[]={}", saved[2].0)))
        .acting_as(&fixture.manager)
        .await
        .assert_exact_json(json!({ "options": [{ "id": saved[2].0, "label": "Oman", "value": null }] }));

    Ok(())
}

#[laravel::test]
async fn the_options_of_the_form_being_answered_are_looked_up_on_demand(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let country = add_choice(&app, &fixture, json!({ "options": [{ "label": "Norway" }] })).await?;
    publish(&mut fixture).await?;
    fixture
        .repository
        .edit_schema(|schema| schema.remove_node(&country, Default::default()))
        .await?;

    app.get(options(&fixture.repository, &country, "active=true"))
        .acting_as(&fixture.manager)
        .await
        .assert_json_path("options.0.label", "Norway");
    app.get(options(&fixture.repository, &country, ""))
        .acting_as(&fixture.manager)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_managers_look_up_options_and_only_those_of_a_choice(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let outsider = User::factory().create().await?;
    let country = add_choice(&app, &fixture, json!({ "options": [{ "label": "Norway" }] })).await?;

    app.get(options(&fixture.repository, &country, ""))
        .await
        .assert_redirect();
    app.get(options(&fixture.repository, &country, ""))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Name" }))
        .await
        .assert_redirect();
    let name = node_labelled(&fixture.repository, "Name").await?.id;

    app.get(options(&fixture.repository, &name, ""))
        .acting_as(&fixture.manager)
        .await
        .assert_not_found();
    app.get(options(&fixture.repository, &NodeId::from("nope".to_owned()), ""))
        .acting_as(&fixture.manager)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_condition_loses_the_options_an_option_set_no_longer_has(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let saved = options_of(&first_node(&fixture.repository).await?).await?;
    let (first, second) = (saved[0].0.as_str(), saved[1].0.as_str());
    let source = format!("node:{town}");

    // An option the set never had is no part of the condition that is saved.
    app.post(format!("{}&after={town}", on_the_page(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Street", "condition": ["in", source, first, "nope", second] }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let street = node_labelled(&fixture.repository, "Street").await?;
    assert_eq!(json!(street.attributes.condition), json!(["in", source, first, second]));

    // The page is told what the options the condition names are called.
    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&format!("set_options.{}@1.{first}", towns.id), "Town 1")
        .equals(&format!("set_options.{}@1.{second}", towns.id), "Town 2")
        .missing(&format!("set_options.{}@1.{}", towns.id, saved[2].0));

    // The first town goes: the condition is left with the other.
    let without_first = import(&fixture.repository, &[("Town 2", None), ("Town 3", None)]).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": without_first.id }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::NodeUpdated);

    let edits = street.edits;
    let street = node_labelled(&fixture.repository, "Street").await?;
    assert_eq!(json!(street.attributes.condition), json!(["in", source, second]));
    // A form that opened the node before would give the option back.
    assert_eq!(street.edits, edits + 1);

    // The other goes too: the condition has nothing left to compare the town to.
    let without_both = import(&fixture.repository, &[("Town 3", None)]).await?;

    app.put(node_seen(&fixture.repository, &town, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": without_both.id }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::NodeUpdatedConditionsIncomplete);

    let street = node_labelled(&fixture.repository, "Street").await?;
    assert_eq!(json!(street.attributes.condition), json!(["in", source]));

    Ok(())
}

#[laravel::test]
async fn a_condition_loses_the_options_an_option_set_no_longer_has_from_each_of_its_rules(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let saved = options_of(&first_node(&fixture.repository).await?).await?;
    let (first, second, third) = (saved[0].0.as_str(), saved[1].0.as_str(), saved[2].0.as_str());
    let source = format!("node:{town}");

    app.post(format!("{}&after={town}", on_the_page(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Name" }))
        .await
        .assert_redirect();
    let name = node_labelled(&fixture.repository, "Name").await?.id;
    let named = json!(["present?", format!("node:{name}")]);

    app.post(format!("{}&after={name}", on_the_page(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "text",
            "label": "Street",
            "condition": ["or", ["in", source, first, second], named, ["=", source, third]],
        }))
        .await
        .assert_redirect();

    // The first and the third towns go: each rule that names one loses it, and the others stay.
    let others = import(&fixture.repository, &[("Town 2", None), ("Town 4", None)]).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": others.id }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::NodeUpdatedConditionsIncomplete);

    let street = node_labelled(&fixture.repository, "Street").await?;
    assert_eq!(
        json!(street.attributes.condition),
        json!(["or", ["in", source, second], named, ["=", source]])
    );

    Ok(())
}

#[laravel::test]
async fn the_page_of_a_form_tells_of_its_option_sets_what_it_doesnt_list(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    publish(&mut fixture).await?;

    // The choice is no longer one in the draft, which may go back to the set it was published with.
    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Town" }))
        .await
        .assert_redirect();

    app.get(route!(schema::show, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(
            &format!("published_option_sets.{town}"),
            format!("{}@1", towns.id).as_str(),
        )
        .equals(&format!("option_sets.{}@1.count", towns.id), 101)
        .equals(
            &format!("option_sets.{}@1.first", towns.id),
            json!(["Town 1", "Town 2", "Town 3"]),
        );

    // Its form looks them up before it is saved as a choice again.
    app.get(options(&fixture.repository, &town, "page=1&search=Town%20101"))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_json_count_at("options", 1)
        .assert_json_path("options.0.label", "Town 101");

    Ok(())
}

#[laravel::test]
async fn a_publication_tells_what_changed_of_the_options_an_option_set_keeps(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let country = add_choice(
        &app,
        &fixture,
        json!({ "options": [{ "label": "France", "value": "fr" }, { "label": "Spain" }] }),
    )
    .await?;
    publish(&mut fixture).await?;

    // The options outgrow the schema: those it listed are the same ones, in an option set.
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    app.put(node_seen(&fixture.repository, &country, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": towns.id, "import_mode": "add" }))
        .await
        .assert_redirect();

    let publication = route!(repositories::publication::create, &fixture.repository)?;
    let added: Vec<serde_json::Value> = (1..=5)
        .map(|town| json!({ "property": "option_added", "label": format!("Town {town}") }))
        .chain([json!({ "property": "other_options", "change": "added", "count": 96 })])
        .collect();

    app.get(&publication)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count("changes", 1)
        .equals("changes.0.properties", json!(added));
    publish(&mut fixture).await?;

    // France is told by its value, Spain by its label, and three towns are left, the other way round.
    let fewer = import(
        &fixture.repository,
        &[
            ("République française", Some("fr")),
            ("Spain", Some("es")),
            ("Town 3", None),
            ("Town 2", None),
            ("Town 1", None),
            ("Atlantis", None),
        ],
    )
    .await?;
    app.put(node_seen(&fixture.repository, &country, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": fewer.id }))
        .await
        .assert_redirect();

    let told = json!([
        { "property": "option_added", "label": "Atlantis" },
        { "property": "option_label", "before": "France", "after": "République française" },
        { "property": "option_value", "label": "Spain", "before": null, "after": "es" },
        { "property": "option_removed", "label": "Town 4" },
        { "property": "option_removed", "label": "Town 5" },
        { "property": "option_removed", "label": "Town 6" },
        { "property": "option_removed", "label": "Town 7" },
        { "property": "option_removed", "label": "Town 8" },
        { "property": "other_options", "change": "removed", "count": 93 },
        { "property": "options_reordered" },
    ]);

    app.get(&publication)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals("changes.0.properties", told.clone());
    publish(&mut fixture).await?;

    // The history tells the same of each publication, the latest first.
    app.get(route!(repositories::revisions::index, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count("revisions", 3)
        .equals("revisions.0.changes.0.properties", told)
        .has_count("revisions.1.changes.0.properties", 6)
        .equals("revisions.2.changes.0.change", "added");

    Ok(())
}

#[laravel::test]
async fn a_choice_that_takes_the_options_it_has_from_another_set_is_unchanged(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    publish(&mut fixture).await?;

    // The import has the options of the set: nothing is written, whichever way it is taken.
    for (edits, mode) in (0..).zip(["replace", "add"]) {
        let same = import_of(&fixture.repository, "Town", 101).await?;

        app.put(node_seen(&fixture.repository, &town, edits))
            .acting_as(&fixture.manager)
            .json(json!({ "kind": "choice", "label": "Country", "import": same.id, "import_mode": mode }))
            .await
            .assert_redirect();

        app.assert_model_missing(&same).await;
    }

    let node = first_node(&fixture.repository).await?;

    assert_eq!((set_of(&node), named_by(&node).version), (towns.id, 1));
    app.assert_database_count("option_set_options", 101).await;
    app.get(route!(repositories::publication::create, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count("changes", 0);

    Ok(())
}

#[laravel::test]
async fn the_changes_to_a_form_tell_the_options_of_option_sets_their_conditions_name(
    app: Application,
) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let saved = options_of(&first_node(&fixture.repository).await?).await?;
    let first = saved[0].0.as_str();

    app.post(format!("{}&after={town}", on_the_page(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Street", "condition": ["=", format!("node:{town}"), first] }))
        .await
        .assert_redirect();

    let label = format!("set_options.{}@1.{first}", towns.id);

    app.get(route!(repositories::publication::create, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&label, "Town 1");
    publish(&mut fixture).await?;

    app.get(route!(repositories::revisions::index, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&label, "Town 1");

    // An option is called what it was in the version of its set that a revision goes by.
    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "changed_options": [{ "id": first, "label": "Paris" }] }))
        .await
        .assert_redirect();

    app.get(route!(schema::show, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&format!("set_options.{}@2.{first}", towns.id), "Paris")
        .equals(
            &format!("published_option_sets.{town}"),
            format!("{}@1", towns.id).as_str(),
        )
        .equals(&format!("option_sets.{}@1.first.0", towns.id), "Town 1")
        .equals(&format!("option_sets.{}@2.first.0", towns.id), "Paris");
    app.get(route!(repositories::revisions::index, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&label, "Town 1");

    Ok(())
}

#[laravel::test]
async fn an_option_set_takes_an_import_in_place_of_its_options_as_a_change_to_them(
    app: Application,
) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let published = first_node(&fixture.repository).await?;
    let before = options_of(&published).await?;
    publish(&mut fixture).await?;

    // The towns but the third, with one before them, one among them and one after them.
    let mut labels: Vec<String> = before.iter().map(|(_, label, _)| label.clone()).collect();
    labels.remove(2);
    labels.insert(0, "Hamlet".to_owned());
    labels.insert(50, "Village".to_owned());
    labels.push("Borough".to_owned());
    let listed: Vec<(&str, Option<&str>)> = labels.iter().map(|label| (label.as_str(), None)).collect();
    let next = import(&fixture.repository, &listed).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": next.id }))
        .await
        .assert_redirect();

    let node = first_node(&fixture.repository).await?;
    let after = options_of(&node).await?;
    let id_of = |options: &[(String, String, Option<String>)], label: &str| {
        let option = options.iter().find(|option| option.1 == label);

        option.map(|option| option.0.clone())
    };

    assert_eq!((set_of(&node), named_by(&node).version), (towns.id, 2));
    assert_eq!(after.iter().map(|option| option.1.as_str()).collect::<Vec<_>>(), labels);
    assert!(
        before
            .iter()
            .all(|(id, label, _)| label == "Town 3" || id_of(&after, label).as_ref() == Some(id))
    );
    assert_eq!(options_of(&published).await?, before);
    app.assert_model_missing(&next).await;
    // The set has a row more for each of the options that are new, and for no other.
    app.assert_database_count("option_sets", 1).await;
    app.assert_database_count("option_set_options", 104).await;

    app.get(route!(repositories::publication::create, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(
            "changes.0.properties",
            json!([
                { "property": "option_added", "label": "Hamlet" },
                { "property": "option_added", "label": "Village" },
                { "property": "option_added", "label": "Borough" },
                { "property": "option_removed", "label": "Town 3" },
            ]),
        );

    Ok(())
}

#[laravel::test]
async fn an_option_set_is_left_for_an_import_once_its_options_have_no_room_between_them(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let mut labels: Vec<String> = (1..=101).map(|number| format!("Town {number}")).collect();

    // Each import has one more option than the last, right after the first: the room there is
    // between two options is halved every time.
    for edits in 0..21 {
        labels.insert(1, format!("Village {edits}"));

        let listed: Vec<(&str, Option<&str>)> = labels.iter().map(|label| (label.as_str(), None)).collect();
        let next = import(&fixture.repository, &listed).await?;

        app.put(node_seen(&fixture.repository, &town, edits))
            .acting_as(&fixture.manager)
            .json(json!({ "kind": "choice", "label": "Country", "import": next.id }))
            .await
            .assert_redirect();

        let node = first_node(&fixture.repository).await?;
        let after = options_of(&node).await?;

        assert_eq!(after.iter().map(|option| option.1.as_str()).collect::<Vec<_>>(), labels);
        assert_eq!(
            set_of(&node),
            if edits < 20 { towns.id } else { next.id },
            "after {edits} imports"
        );
    }

    app.assert_database_count("option_sets", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_option_set_is_left_for_an_import_that_has_little_of_it_as_it_is(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let published = first_node(&fixture.repository).await?;
    let before = options_of(&published).await?;
    publish(&mut fixture).await?;

    // The same towns the other way round: none can stay where it is.
    let labels: Vec<&str> = before.iter().rev().map(|(_, label, _)| label.as_str()).collect();
    let listed: Vec<(&str, Option<&str>)> = labels.iter().map(|label| (*label, None)).collect();
    let reversed = import(&fixture.repository, &listed).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": reversed.id }))
        .await
        .assert_redirect();

    let node = first_node(&fixture.repository).await?;
    let after = options_of(&node).await?;

    // The import is the set of the choice from then on, and its options are who they were.
    assert_eq!((set_of(&node), named_by(&node).version), (reversed.id, 1));
    assert_eq!(after, before.iter().rev().cloned().collect::<Vec<_>>());
    assert_eq!(options_of(&published).await?, before);

    // So is one that has few of the options the set has: here, the first of them and no other.
    let mut labels: Vec<String> = (1..=100).map(|number| format!("Village {number}")).collect();
    labels.insert(0, "Town 101".to_owned());
    let listed: Vec<(&str, Option<&str>)> = labels.iter().map(|label| (label.as_str(), None)).collect();
    let villages = import(&fixture.repository, &listed).await?;

    app.put(node_seen(&fixture.repository, &town, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "import": villages.id }))
        .await
        .assert_redirect();

    let node = first_node(&fixture.repository).await?;

    assert_eq!((set_of(&node), named_by(&node).version), (villages.id, 1));
    assert_eq!(options_of(&node).await?[0], after[0]);
    // The set the draft named in between was never published, and goes. The first one stays as
    // it was published.
    app.assert_model_missing(&reversed).await;
    assert_eq!(options_of(&published).await?, before);
    app.assert_database_count("option_sets", 2).await;
    app.assert_database_count("option_set_options", 202).await;

    Ok(())
}

#[laravel::test]
async fn a_choice_changes_some_of_the_options_its_option_set_keeps(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    let id = |place: usize| before[place].0.as_str();

    // The third and the fourth take the label of each other, and a value left blank is none.
    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Town",
            "changed_options": [
                { "id": id(0), "label": " Paris ", "value": "75" },
                { "id": id(2), "label": "Town 4", "value": " " },
                { "id": id(3), "label": "Town 3" },
            ],
            "removed_options": [id(1)],
        }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let node = first_node(&fixture.repository).await?;
    let after = options_of(&node).await?;

    assert_eq!(set_of(&node), towns.id);
    assert_eq!(after.len(), 100);
    assert_eq!(
        labels(&after[..4]),
        [
            ("Paris", Some("75")),
            ("Town 4", None),
            ("Town 3", None),
            ("Town 5", None)
        ]
    );
    assert_eq!([&after[0].0, &after[1].0, &after[2].0], [id(0), id(2), id(3)]);

    // The option that is gone leaves a place that the first options are told without.
    app.get(route!(schema::show, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&format!("option_sets.{}@1.count", towns.id), 100)
        .equals(
            &format!("option_sets.{}@1.first", towns.id),
            json!(["Paris", "Town 4", "Town 3"]),
        );

    // Whoever looks for it finds the option under the label it has from then on.
    app.get(options(&fixture.repository, &town, "search=pari"))
        .acting_as(&fixture.manager)
        .await
        .assert_json_path("total", 1)
        .assert_json_path("options", json!([{ "id": id(0), "label": "Paris", "value": "75" }]));

    Ok(())
}

#[laravel::test]
async fn a_form_that_is_out_of_date_is_told_so_rather_than_of_its_options(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Town" }))
        .await
        .assert_redirect();

    // The choice no longer has an option set, and the import is one that was taken.
    for options in [
        json!({ "removed_options": [before[0].0] }),
        json!({ "import": towns.id }),
    ] {
        let mut node = json!({ "kind": "choice", "label": "Town" });
        node.as_object_mut()
            .expect("a node")
            .extend(options.as_object().expect("what the choice is told").clone());

        app.put(node_seen(&fixture.repository, &town, 0))
            .acting_as(&fixture.manager)
            .json(node)
            .await
            .assert_invalid(&["node"]);
    }

    Ok(())
}

#[laravel::test]
async fn the_options_of_a_published_option_set_change_in_another_version(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    publish(&mut fixture).await?;

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Country",
            "changed_options": [{ "id": before[0].0, "label": "Paris" }],
            "removed_options": [before[1].0],
        }))
        .await
        .assert_redirect();

    let node = first_node(&fixture.repository).await?;
    let published = SetVersion {
        version: 1,
        ..named_by(&node)
    };

    assert_eq!((set_of(&node), named_by(&node).version), (towns.id, 2));
    assert_eq!(options_of(&node).await?.len(), 100);
    assert_eq!(OptionSet::options_of(&published.filling(Vec::new())).await?.len(), 101);
    assert_eq!(
        OptionSet::options_of(&published.filling(Vec::new())).await?[0].label,
        "Town 1"
    );

    app.get(route!(repositories::publication::create, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(
            "changes.0.properties",
            json!([
                { "property": "option_label", "before": "Town 1", "after": "Paris" },
                { "property": "option_removed", "label": "Town 2" },
            ]),
        );

    // An option that is given back the label it was published with has not changed.
    app.put(node_seen(&fixture.repository, &town, 1))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Country",
            "changed_options": [{ "id": before[0].0, "label": "Town 1" }],
        }))
        .await
        .assert_redirect();

    app.get(route!(repositories::publication::create, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(
            "changes.0.properties",
            json!([{ "property": "option_removed", "label": "Town 2" }]),
        );

    Ok(())
}

#[laravel::test]
async fn a_published_option_set_is_not_copied_for_what_changes_nothing(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    publish(&mut fixture).await?;

    // The options it has already, an option as it is, and one it never had.
    let again = import_of(&fixture.repository, "Town", 101).await?;
    let unchanged = [
        json!({ "import": again.id, "import_mode": "add" }),
        json!({ "changed_options": [{ "id": before[0].0, "label": " Town 1 " }] }),
        json!({ "changed_options": [{ "id": "zzzzz", "label": "Town 2" }], "removed_options": ["zzzzz"] }),
    ];

    for (edits, said) in (0..).zip(unchanged) {
        let mut node = json!({ "kind": "choice", "label": "Country" });
        node.as_object_mut()
            .expect("a node")
            .extend(said.as_object().expect("what the choice is told").clone());

        app.put(node_seen(&fixture.repository, &town, edits))
            .acting_as(&fixture.manager)
            .json(node)
            .await
            .assert_redirect();

        assert_eq!(set_of(&first_node(&fixture.repository).await?), towns.id);
    }

    app.assert_database_count("option_sets", 1).await;
    assert_eq!(options_of(&first_node(&fixture.repository).await?).await?, before);

    Ok(())
}

#[laravel::test]
async fn an_option_set_refuses_the_changes_that_leave_its_options_alike_or_none(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns: Vec<(String, String)> = (1..=101)
        .map(|town| (format!("Town {town}"), town.to_string()))
        .collect();
    let towns: Vec<(&str, Option<&str>)> = towns
        .iter()
        .map(|(label, value)| (label.as_str(), Some(value.as_str())))
        .collect();
    let towns = import(&fixture.repository, &towns).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let before = options_of(&first_node(&fixture.repository).await?).await?;
    let id = |place: usize| before[place].0.as_str();
    let all: Vec<&str> = before.iter().map(|(id, ..)| id.as_str()).collect();

    let refused = [
        // The label, then the value, of an option the set keeps as it is.
        json!({ "changed_options": [{ "id": id(0), "label": "Town 2", "value": "1" }] }),
        json!({ "changed_options": [{ "id": id(0), "label": "Town 1", "value": "2" }] }),
        // The same label for two of the options that change.
        json!({ "changed_options": [
            { "id": id(0), "label": "Paris", "value": "1" },
            { "id": id(1), "label": "Paris", "value": "2" },
        ] }),
        json!({ "removed_options": all }),
    ];

    for change in refused {
        let mut node = json!({ "kind": "choice", "label": "Town" });
        node.as_object_mut()
            .expect("a node")
            .extend(change.as_object().expect("a change").clone());

        app.put(node_seen(&fixture.repository, &town, 0))
            .acting_as(&fixture.manager)
            .json(node)
            .await
            .assert_invalid(&["options"]);
    }

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "changed_options": [{ "id": id(0), "label": " " }] }))
        .await
        .assert_invalid(&["changed_options.0.label"]);

    // The same option twice, whatever each says of it.
    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "changed_options": [
            { "id": id(0), "label": "Paris" },
            { "id": id(0), "label": "Lyon" },
        ] }))
        .await
        .assert_invalid(&["node"]);

    assert_eq!(options_of(&first_node(&fixture.repository).await?).await?, before);

    // An option takes the label and the value of one that is removed with it.
    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Town",
            "changed_options": [{ "id": id(0), "label": "Town 2", "value": "2" }],
            "removed_options": [id(1)],
        }))
        .await
        .assert_redirect();

    // A choice that lists its options has no option set to change.
    let fixture = self::fixture().await?;
    let country = add_choice(
        &app,
        &fixture,
        json!({ "options": [{ "label": "France" }, { "label": "Spain" }] }),
    )
    .await?;
    let listed = options_of(&first_node(&fixture.repository).await?).await?;

    app.put(node_seen(&fixture.repository, &country, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "removed_options": [listed[0].0] }))
        .await
        .assert_invalid(&["options"]);

    Ok(())
}

#[laravel::test]
async fn the_options_of_a_set_are_named_however_many_are_asked_for(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let set = named_by(&first_node(&fixture.repository).await?);

    // More than a query takes parameters, with those of another set, which has none of them.
    let held = OptionSet::find_or_fail(set.option_set_id).await?.options().await?;
    let unknown: Vec<OptionId> =
        serde_json::from_value(json!((0..70_000).map(|n| format!("unknown{n}")).collect::<Vec<_>>()))?;
    let other = SetVersion {
        option_set_id: Uuid::from_bytes([7; 16]),
        version: 1,
    };
    let asked: HashSet<_> = held
        .iter()
        .map(|option| &option.id)
        .chain(&unknown)
        .flat_map(|id| [(set, id.clone()), (other, id.clone())])
        .collect();

    let labels = OptionSet::labels(&asked).await?;

    assert_eq!(labels.len(), 1);
    assert_eq!(labels[&set].len(), 101);
    assert_eq!(labels[&set][&held[0].id], "Town 1");

    Ok(())
}

#[laravel::test]
async fn a_condition_loses_the_options_that_are_removed_from_an_option_set(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;
    let saved = options_of(&first_node(&fixture.repository).await?).await?;
    let source = format!("node:{town}");

    app.post(format!("{}&after={town}", on_the_page(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Street", "condition": ["in", source, saved[0].0, saved[1].0] }))
        .await
        .assert_redirect();

    app.put(node_seen(&fixture.repository, &town, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Country", "removed_options": [saved[0].0] }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::NodeUpdated);

    let street = node_labelled(&fixture.repository, "Street").await?;
    assert_eq!(json!(street.attributes.condition), json!(["in", source, saved[1].0]));

    Ok(())
}

#[laravel::test]
async fn managers_go_through_the_options_of_a_choice_a_page_at_a_time(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let towns = import_of(&fixture.repository, "Town", 101).await?;
    let town = add_choice(&app, &fixture, json!({ "import": towns.id })).await?;

    app.get(options(&fixture.repository, &town, "page=1"))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_json_path("total", 101)
        .assert_json_path("per_page", 20)
        .assert_json_count_at("options", 20)
        .assert_json_path("options.0.label", "Town 1");

    app.get(options(&fixture.repository, &town, "page=6"))
        .acting_as(&fixture.manager)
        .await
        .assert_json_count_at("options", 1)
        .assert_json_path("options.0.label", "Town 101");

    // The pages of a search are those of the options whose label has the text, in their order.
    app.get(options(&fixture.repository, &town, "page=1&search=town%201"))
        .acting_as(&fixture.manager)
        .await
        .assert_json_path("total", 13)
        .assert_json_path("options.0.label", "Town 1")
        .assert_json_path("options.1.label", "Town 10")
        .assert_json_path("options.12.label", "Town 101");

    Ok(())
}
