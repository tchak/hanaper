use app::http::Notice;
use app::http::handlers::repositories::schema;
use app::models::schema::{Audience, Node, NodeId, NodeKind, Unit};
use app::models::{Organization, Repository, User, UserAgent};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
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

/// Publishes the repository, as its manager would from their browser.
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

fn node(repository: &Repository, id: &NodeId) -> String {
    format!("{}/{id}", nodes(repository))
}

/// The node, as a form that opened it after so many changes to it saves it.
fn node_seen(repository: &Repository, id: &NodeId, edits: u32) -> String {
    format!("{}?edits={edits}", node(repository, id))
}

fn position(repository: &Repository, id: &NodeId) -> String {
    format!("{}/position", node(repository, id))
}

/// What the only page of the draft holds.
async fn schema_of(repository: &Repository) -> laravel::Result<Vec<Node>> {
    Ok(on_page(&repository.draft_revision().first_or_fail().await?.schema).to_vec())
}

/// The labels of the nodes in order, each followed by what it holds: `Identity[Name Age] Notes`.
fn outline(nodes: &[Node]) -> String {
    let labels: Vec<String> = nodes
        .iter()
        .map(|node| match node.children.is_empty() {
            true => node.attributes.label.clone(),
            false => format!("{}[{}]", node.attributes.label, outline(&node.children)),
        })
        .collect();

    labels.join(" ")
}

/// Adds a node through the application and gives its id: the node of that label. Its `parent`
/// and `after` say where it goes, on the page unless told otherwise.
async fn add(app: &Application, fixture: &Fixture, mut node: serde_json::Value) -> laravel::Result<NodeId> {
    let label = node["label"].as_str().expect("the node has a label").to_owned();
    let mut place = |key: &str| Some(node.as_object_mut()?.remove(key)?.as_str()?.to_owned());
    let parent = place("parent").unwrap_or_else(|| PAGE.to_owned());
    let after = place("after")
        .map(|after| format!("&after={after}"))
        .unwrap_or_default();

    app.post(format!("{}?parent={parent}{after}", nodes(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(node)
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    fn find(nodes: &[Node], label: &str) -> Option<NodeId> {
        nodes.iter().find_map(|node| match node.attributes.label == label {
            true => Some(node.id.clone()),
            false => find(&node.children, label),
        })
    }

    Ok(find(&schema_of(&fixture.repository).await?, &label).expect("the node was added"))
}

#[laravel::test]
async fn managers_see_the_schema_of_the_draft(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let identity = add(&app, &fixture, json!({ "kind": "section", "label": "Identity" })).await?;
    add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Name", "required": true, "parent": identity }),
    )
    .await?;

    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Schema")
        .equals("repository.id", fixture.repository.id)
        .equals("organization.id", fixture.repository.organization_id)
        .has_count("nodes.0.children", 1)
        .equals("nodes.0.children.0.type", "section")
        .equals("nodes.0.children.0.label", "Identity")
        .equals("nodes.0.children.0.children.0.type", "text")
        .equals("nodes.0.children.0.children.0.required", true)
        .equals("limits.nodes", 500)
        .equals("limits.section_depth", 3)
        .equals("limits.decimals", 3)
        .equals("limits.text_length", 100_000);

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "boolean", "label": "Consent" }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .component("Repositories/Schema")
        .has_count("nodes.0.children", 2)
        .equals("nodes.0.children.0.label", "Consent")
        .flash("notice", Notice::NodeAdded);

    Ok(())
}

#[laravel::test]
async fn the_schema_is_for_the_managers_of_the_repository(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let stranger = User::factory().create().await?;
    let name = add(&app, &fixture, json!({ "kind": "text", "label": "Name" })).await?;

    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.post(on_the_page(&fixture.repository))
        .acting_as(&stranger)
        .json(json!({ "kind": "text", "label": "Age" }))
        .await
        .assert_not_found();
    app.put(node_seen(&fixture.repository, &name, 0))
        .acting_as(&stranger)
        .json(json!({ "kind": "text", "label": "Alias" }))
        .await
        .assert_not_found();
    app.put(position(&fixture.repository, &name))
        .acting_as(&stranger)
        .json(json!({}))
        .await
        .assert_not_found();
    app.delete(node(&fixture.repository, &name))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    assert_eq!(outline(&schema_of(&fixture.repository).await?), "Name");

    Ok(())
}

#[laravel::test]
async fn a_node_is_added_where_it_is_asked_for(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    let identity = add(&app, &fixture, json!({ "kind": "section", "label": "Identity" })).await?;
    let name = add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Name", "parent": identity }),
    )
    .await?;
    add(
        &app,
        &fixture,
        json!({ "kind": "integer", "label": "Age", "min": 0, "max": 150, "parent": identity, "after": name }),
    )
    .await?;
    add(
        &app,
        &fixture,
        json!({ "kind": "notice", "label": "Welcome", "level": "warning" }),
    )
    .await?;

    let schema = schema_of(&fixture.repository).await?;

    assert_eq!(outline(&schema), "Welcome Identity[Name Age]");
    assert_eq!(
        schema[1].children[1].attributes.kind,
        NodeKind::Integer {
            required: false,
            positive: false,
            min: Some(0),
            max: Some(150),
            unit: None,
        }
    );

    Ok(())
}

#[laravel::test]
async fn a_node_is_added_with_attributes_that_make_sense(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let invalid = [
        (json!({ "kind": "text", "label": " " }), "label"),
        (json!({ "kind": "text", "label": "\u{200b}" }), "label"),
        (json!({ "kind": "text", "label": "First\nname" }), "label"),
        (json!({ "kind": "sheet", "label": "Name" }), "kind"),
        (
            json!({ "kind": "text", "label": "Name", "max_length": 0 }),
            "max_length",
        ),
        (
            json!({ "kind": "text_long", "label": "Story", "max_length": 0 }),
            "max_length",
        ),
        (
            json!({ "kind": "text_long", "label": "Story", "max_length": 100_001 }),
            "max_length",
        ),
        (
            json!({ "kind": "date", "label": "Birth", "earliest": "-009999-01-01" }),
            "earliest",
        ),
        (
            json!({ "kind": "datetime", "label": "Birth", "latest": "0000-01-01T00:00" }),
            "latest",
        ),
        (json!({ "kind": "integer", "label": "Age", "min": 1.5 }), "min"),
        (json!({ "kind": "integer", "label": "Age", "max": 1e20 }), "max"),
        (json!({ "kind": "float", "label": "Ratio", "min": 2, "max": 1 }), "min"),
        (json!({ "kind": "float", "label": "Ratio", "max": 0.1234 }), "max"),
        (json!({ "kind": "float", "label": "Ratio", "max": 1e300 }), "max"),
        (json!({ "kind": "choice", "label": "Status" }), "options"),
        (
            json!({ "kind": "choice", "label": "Status", "options": vec![json!({ "label": "Single" }); 101] }),
            "options",
        ),
        (
            json!({ "kind": "choice", "label": "Status", "options": [{ "label": "Single" }, { "label": "Single" }] }),
            "options",
        ),
        (
            json!({ "kind": "choice", "label": "Status", "options": [{ "label": "" }] }),
            "options.0.label",
        ),
        (
            json!({ "kind": "choice", "label": "Status", "options": [{ "label": "Single", "value": "a\nb" }] }),
            "options.0.value",
        ),
    ];

    for (node, field) in invalid {
        app.post(on_the_page(&fixture.repository))
            .acting_as(&fixture.manager)
            .json(node)
            .await
            .assert_invalid(&[field]);
    }

    assert_eq!(schema_of(&fixture.repository).await?, []);

    Ok(())
}

#[laravel::test]
async fn updating_a_node_replaces_its_attributes(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let status = add(
        &app,
        &fixture,
        json!({ "kind": "choice", "label": "Status", "options": [{ "label": "Single" }, { "label": "Married" }] }),
    )
    .await?;
    let [single, _] = options_of(&schema_of(&fixture.repository).await?[0]);

    app.put(node_seen(&fixture.repository, &status, 0))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Marital status",
            "description": "As of today.",
            "required": true,
            "options": [{ "id": single.0, "label": "Not married", "value": "single" }, { "label": "Widowed" }],
        }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let schema = schema_of(&fixture.repository).await?;
    let [not_married, widowed] = options_of(&schema[0]);

    assert_eq!(schema[0].id, status);
    assert_eq!(schema[0].attributes.label, "Marital status");
    assert_eq!(schema[0].attributes.description.as_deref(), Some("As of today."));
    assert_eq!(
        not_married,
        (single.0.clone(), "Not married".to_owned(), Some("single".to_owned()))
    );
    assert_eq!(widowed.1, "Widowed");
    assert_ne!(widowed.0, single.0);

    Ok(())
}

#[laravel::test]
async fn a_field_takes_any_type_of_field_until_it_is_published(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let identity = add(&app, &fixture, json!({ "kind": "section", "label": "Identity" })).await?;
    let age = add(
        &app,
        &fixture,
        json!({ "kind": "choice", "label": "Age", "options": [{ "label": "Adult" }], "parent": identity }),
    )
    .await?;
    let page = |repository: &Repository| format!("/repositories/{}/schema", repository.id);

    app.put(node_seen(&fixture.repository, &age, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "integer", "label": "Age", "required": true, "min": 0, "max": 120 }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);
    app.put(node_seen(&fixture.repository, &identity, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "repetition", "label": "Identity" }))
        .await
        .assert_invalid(&["kind"]);

    let nodes = schema_of(&fixture.repository).await?;

    assert_eq!(outline(&nodes), "Identity[Age]");
    assert_eq!(
        nodes[0].children[0].attributes.kind,
        NodeKind::Integer {
            required: true,
            positive: false,
            min: Some(0),
            max: Some(120),
            unit: None,
        }
    );

    // The page is told what each node can become: any other type of field, while it is a draft.
    app.get(page(&fixture.repository))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count(&format!("retypes.{age}"), 8)
        .equals(&format!("retypes.{age}.0"), "text")
        .missing(&format!("published_types.{age}"));

    publish(&mut fixture).await?;

    app.get(page(&fixture.repository))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count(&format!("retypes.{age}"), 3)
        .equals(&format!("retypes.{age}.0"), "text")
        .equals(&format!("retypes.{age}.1"), "text_long")
        .equals(&format!("retypes.{age}.2"), "float")
        .equals(&format!("published_types.{age}"), "integer");

    app.put(node_seen(&fixture.repository, &age, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "date", "label": "Age" }))
        .await
        .assert_invalid(&["kind"]);
    app.put(node_seen(&fixture.repository, &age, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "float", "label": "Age", "min": 0.5 }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        schema_of(&fixture.repository).await?[0].children[0].attributes.kind,
        NodeKind::Float {
            required: false,
            positive: false,
            min: Some(0.5),
            max: None,
            unit: None,
        }
    );

    // It is still told as it was published, whatever it is by now.
    app.get(page(&fixture.repository))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&format!("published_types.{age}"), "integer");

    Ok(())
}

#[laravel::test]
async fn a_number_keeps_a_unit_it_converts_to_once_it_is_published_with_one(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let page = |repository: &Repository| format!("/repositories/{}/schema", repository.id);

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "integer", "label": "Height", "unit": "furlong" }))
        .await
        .assert_invalid(&["unit"]);

    let height = add(
        &app,
        &fixture,
        json!({ "kind": "integer", "label": "Height", "min": 50, "max": 250, "unit": "kg" }),
    )
    .await?;

    // Until it is published, it takes any unit.
    app.put(node_seen(&fixture.repository, &height, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "integer", "label": "Height", "min": 50, "max": 250, "unit": "cm" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    // The page is told what the units are worth, to count the bounds of a number in another.
    app.get(page(&fixture.repository))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count("units", 19)
        .equals("units.3.unit", "km")
        .equals("units.3.dimension", "length")
        .equals("units.3.ratio", 1_000_000)
        .equals("nodes.0.children.0.unit", "cm")
        .missing(&format!("published_units.{height}"));

    publish(&mut fixture).await?;

    app.put(node_seen(&fixture.repository, &height, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "integer", "label": "Height", "unit": "kg" }))
        .await
        .assert_invalid(&["unit"]);
    app.put(node_seen(&fixture.repository, &height, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "integer", "label": "Height" }))
        .await
        .assert_invalid(&["unit"]);
    app.put(node_seen(&fixture.repository, &height, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "float", "label": "Height", "min": 0.5, "max": 2.5, "unit": "m" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.kind,
        NodeKind::Float {
            required: false,
            positive: false,
            min: Some(0.5),
            max: Some(2.5),
            unit: Some(Unit::Metre),
        }
    );

    // It is still told as it was published, whatever its unit is by now.
    app.get(page(&fixture.repository))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals(&format!("published_units.{height}"), "cm");

    Ok(())
}

#[laravel::test]
async fn a_text_takes_several_lines_once_it_is_asked_to(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let story = add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Story", "max_length": 200 }),
    )
    .await?;

    publish(&mut fixture).await?;

    app.put(node_seen(&fixture.repository, &story, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text_long", "label": "Story", "required": true, "max_length": 2000 }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.kind,
        NodeKind::TextLong {
            required: true,
            max_length: Some(2000),
        }
    );

    // It can go back to taking one line, and nothing else.
    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count(&format!("retypes.{story}"), 1)
        .equals(&format!("retypes.{story}.0"), "text")
        .equals(&format!("published_types.{story}"), "text");

    Ok(())
}

#[laravel::test]
async fn a_choice_takes_several_options_once_it_is_asked_to(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let languages = add(
        &app,
        &fixture,
        json!({ "kind": "choice", "label": "Languages", "options": [{ "label": "French" }, { "label": "Welsh" }] }),
    )
    .await?;
    let [french, welsh] = options_of(&schema_of(&fixture.repository).await?[0]);
    let several = json!({
        "kind": "choice_list",
        "label": "Languages",
        "options": [{ "id": french.0, "label": "French" }, { "id": welsh.0, "label": "Welsh" }],
    });

    publish(&mut fixture).await?;

    app.put(node_seen(&fixture.repository, &languages, 0))
        .acting_as(&fixture.manager)
        .json(several)
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let schema = schema_of(&fixture.repository).await?;

    assert!(matches!(schema[0].attributes.kind, NodeKind::ChoiceList { .. }));
    assert_eq!(options_of(&schema[0]), [french, welsh]);

    // It can go back to taking one, or become text, and nothing else.
    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count(&format!("retypes.{languages}"), 3)
        .equals(&format!("retypes.{languages}.0"), "text")
        .equals(&format!("retypes.{languages}.1"), "text_long")
        .equals(&format!("retypes.{languages}.2"), "choice")
        .equals(&format!("published_types.{languages}"), "choice");

    // A choice of several options needs its options as any choice does.
    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice_list", "label": "Skills" }))
        .await
        .assert_invalid(&["options"]);

    Ok(())
}

#[laravel::test]
async fn a_published_choice_saved_as_a_text_takes_its_options_back(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let status = add(
        &app,
        &fixture,
        json!({ "kind": "choice", "label": "Status", "options": [{ "label": "Single" }] }),
    )
    .await?;
    let [single] = options_of(&schema_of(&fixture.repository).await?[0]);

    publish(&mut fixture).await?;

    // The page is told the options the choice was published with, once it has none.
    app.put(node_seen(&fixture.repository, &status, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Status" }))
        .follow_redirects()
        .await
        .assert_inertia()
        .missing("nodes.0.options")
        .equals(&format!("published_options.{status}.0.id"), single.0.as_str());

    app.put(node_seen(&fixture.repository, &status, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Status", "options": [{ "id": single.0, "label": "Single" }] }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(options_of(&schema_of(&fixture.repository).await?[0]), [single]);

    Ok(())
}

#[laravel::test]
async fn a_date_is_kept_to_the_past_only_while_it_is_asked_to_be(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let birth = add(
        &app,
        &fixture,
        json!({ "kind": "date", "label": "Date of birth", "past": true }),
    )
    .await?;

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.kind,
        NodeKind::Date {
            required: false,
            past: true,
            min: None,
            max: None,
        }
    );

    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("nodes.0.children.0.type", "date")
        .equals("nodes.0.children.0.past", true);

    app.put(node_seen(&fixture.repository, &birth, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "date", "label": "Date of birth", "required": true }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.kind,
        NodeKind::Date {
            required: true,
            past: false,
            min: None,
            max: None,
        }
    );

    Ok(())
}

#[laravel::test]
async fn a_date_in_the_past_is_bounded_in_the_past(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let birth = add(&app, &fixture, json!({ "kind": "date", "label": "Date of birth" })).await?;
    let today = laravel::time::today();

    app.put(node_seen(&fixture.repository, &birth, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "date", "label": "Date of birth", "past": true, "earliest": "1900-01-01", "latest": "2999-01-01" }))
        .await
        .assert_invalid(&["latest"]);
    app.put(node_seen(&fixture.repository, &birth, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "date", "label": "Date of birth", "earliest": "the first of May" }))
        .await
        .assert_invalid(&["earliest"]);
    app.put(node_seen(&fixture.repository, &birth, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "date", "label": "Date of birth", "earliest": "2000-01-02", "latest": "2000-01-01" }))
        .await
        .assert_invalid(&["earliest"]);

    // Today is in the past already.
    app.put(node_seen(&fixture.repository, &birth, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "date", "label": "Date of birth", "past": true, "earliest": "1900-01-01", "latest": today }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.kind,
        NodeKind::Date {
            required: false,
            past: true,
            min: Some("1900-01-01".parse()?),
            max: Some(today),
        }
    );

    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals("nodes.0.children.0.min", "1900-01-01");

    Ok(())
}

#[laravel::test]
async fn the_past_goes_as_far_as_it_is_anywhere(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let add_up_to = |kind: &str, latest: &str| {
        app.post(on_the_page(&fixture.repository))
            .acting_as(&fixture.manager)
            .json(json!({ "kind": kind, "label": "Arrival", "past": true, "latest": latest }))
    };

    // Already the 11th in Paris.
    app.travel_to("2024-05-10T22:30:00Z".parse::<Timestamp>()?);

    add_up_to("date", "2024-05-11").await.assert_redirect();
    add_up_to("date", "2024-05-12").await.assert_invalid(&["latest"]);
    add_up_to("datetime", "2024-05-11T00:30").await.assert_redirect();
    add_up_to("datetime", "2024-05-11T12:31")
        .await
        .assert_invalid(&["latest"]);

    Ok(())
}

#[laravel::test]
async fn a_number_is_kept_positive_only_while_it_is_asked_to_be(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let children = add(
        &app,
        &fixture,
        json!({ "kind": "integer", "label": "Children", "positive": true }),
    )
    .await?;

    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .equals("nodes.0.children.0.type", "integer")
        .equals("nodes.0.children.0.positive", true);

    app.put(node_seen(&fixture.repository, &children, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "float", "label": "Children", "min": -1 }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.kind,
        NodeKind::Float {
            required: false,
            positive: false,
            min: Some(-1.0),
            max: None,
            unit: None,
        }
    );

    Ok(())
}

#[laravel::test]
async fn a_positive_number_has_no_negative_bound(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let add_within = |kind: &str, min: f64, max: f64| {
        app.post(on_the_page(&fixture.repository))
            .acting_as(&fixture.manager)
            .json(json!({ "kind": kind, "label": "Children", "positive": true, "min": min, "max": max }))
    };

    for kind in ["integer", "float"] {
        add_within(kind, -1.0, 12.0).await.assert_invalid(&["min"]);
        add_within(kind, -2.0, -1.0).await.assert_invalid(&["min", "max"]);
        // Zero is positive enough.
        add_within(kind, 0.0, 0.0).await.assert_redirect();
    }

    Ok(())
}

#[laravel::test]
async fn a_date_and_time_is_kept_to_the_minute(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let arrival = add(&app, &fixture, json!({ "kind": "datetime", "label": "Arrival" })).await?;
    let in_a_year = laravel::now()
        .datetime()
        .saturating_add(laravel::time::ToSpan::days(365));

    app.put(node_seen(&fixture.repository, &arrival, 0))
        .acting_as(&fixture.manager)
        .json(
            json!({ "kind": "datetime", "label": "Arrival", "past": true, "earliest": in_a_year, "latest": in_a_year }),
        )
        .await
        .assert_invalid(&["earliest", "latest"]);
    app.put(node_seen(&fixture.repository, &arrival, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "datetime", "label": "Arrival", "latest": "10 May at noon" }))
        .await
        .assert_invalid(&["latest"]);
    app.put(node_seen(&fixture.repository, &arrival, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "datetime", "label": "Arrival", "past": true, "earliest": "2024-05-10T14:30:45" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.kind,
        NodeKind::DateTime {
            required: false,
            past: true,
            min: Some("2024-05-10T14:30".parse()?),
            max: None,
        }
    );

    Ok(())
}

#[laravel::test]
async fn a_node_changed_meanwhile_is_not_overwritten(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let status = add(
        &app,
        &fixture,
        json!({ "kind": "choice", "label": "Status", "options": [{ "label": "Single" }] }),
    )
    .await?;
    let [single] = options_of(&schema_of(&fixture.repository).await?[0]);
    let single = json!({ "id": single.0, "label": "Single" });

    // Someone adds an option, which a form opened before knows nothing of.
    app.put(node_seen(&fixture.repository, &status, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Status", "options": [single, { "label": "Married" }] }))
        .await
        .assert_redirect();
    app.put(node_seen(&fixture.repository, &status, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Marital status", "options": [single] }))
        .await
        .assert_invalid_messages(&[("node", "has been changed")]);

    let schema = schema_of(&fixture.repository).await?;
    let [_, married] = options_of(&schema[0]);

    assert_eq!(schema[0].attributes.label, "Status");
    assert_eq!(schema[0].edits, 1);

    // Opened again, it is changed as it is now.
    app.put(node_seen(&fixture.repository, &status, 1))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Marital status",
            "options": [single, { "id": married.0, "label": "Married" }],
        }))
        .await
        .assert_redirect();

    assert_eq!(
        schema_of(&fixture.repository).await?[0].attributes.label,
        "Marital status"
    );

    // A change that doesn't say what it saw of the node can't be held to it.
    app.put(node(&fixture.repository, &status))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Status", "options": [single] }))
        .await
        .assert_bad_request();

    Ok(())
}

#[laravel::test]
async fn a_node_the_schema_has_no_place_for_goes_back_to_its_form(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let identity = add(&app, &fixture, json!({ "kind": "section", "label": "Identity" })).await?;

    app.delete(node(&fixture.repository, &identity))
        .acting_as(&fixture.manager)
        .await
        .assert_redirect();

    // The section was removed while the form of a node to add to it was open.
    app.post(format!("{}?parent={identity}", nodes(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Name" }))
        .await
        .assert_invalid(&["node"]);
    app.put(node_seen(&fixture.repository, &identity, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "section", "label": "Who you are" }))
        .await
        .assert_invalid(&["node"]);

    Ok(())
}

/// The inline options of a choice, as `(id, label, value)`.
fn options_of<const N: usize>(node: &Node) -> [(String, String, Option<String>); N] {
    let Some(items) = node.attributes.kind.inline_options() else {
        panic!("expected a choice with inline options");
    };

    let options: Vec<_> = items
        .iter()
        .map(|item| &item.option)
        .map(|option| {
            (
                option.id.as_str().to_owned(),
                option.label.clone(),
                option.value.clone(),
            )
        })
        .collect();

    options.try_into().expect("the choice has that many options")
}

#[laravel::test]
async fn a_node_moves_to_where_it_is_sent(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    let name = add(&app, &fixture, json!({ "kind": "text", "label": "Name" })).await?;
    let age = add(&app, &fixture, json!({ "kind": "text", "label": "Age", "after": name })).await?;
    let children = add(
        &app,
        &fixture,
        json!({ "kind": "repetition", "label": "Children", "after": age }),
    )
    .await?;

    app.put(position(&fixture.repository, &age))
        .acting_as(&fixture.manager)
        .json(json!({ "parent": PAGE }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    assert_eq!(outline(&schema_of(&fixture.repository).await?), "Age Name Children");

    app.put(position(&fixture.repository, &age))
        .acting_as(&fixture.manager)
        .json(json!({ "parent": PAGE, "after": name }))
        .await
        .assert_redirect();

    assert_eq!(outline(&schema_of(&fixture.repository).await?), "Name Age Children");

    app.put(position(&fixture.repository, &age))
        .acting_as(&fixture.manager)
        .json(json!({ "parent": children }))
        .await
        .assert_conflict();

    assert_eq!(outline(&schema_of(&fixture.repository).await?), "Name Age Children");

    Ok(())
}

#[laravel::test]
async fn removing_a_node_takes_a_say_on_what_it_holds(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    let identity = add(&app, &fixture, json!({ "kind": "section", "label": "Identity" })).await?;
    let name = add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Name", "parent": identity }),
    )
    .await?;
    let contact = add(
        &app,
        &fixture,
        json!({ "kind": "section", "label": "Contact", "after": identity }),
    )
    .await?;
    add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Email", "parent": contact }),
    )
    .await?;

    app.delete(node(&fixture.repository, &identity))
        .acting_as(&fixture.manager)
        .await
        .assert_conflict();

    assert_eq!(
        outline(&schema_of(&fixture.repository).await?),
        "Identity[Name] Contact[Email]"
    );

    app.delete(format!("{}?children=lift", node(&fixture.repository, &identity)))
        .acting_as(&fixture.manager)
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);
    // As by whoever was shown the section before the email was added to it.
    app.delete(format!(
        "{}?children=remove&held=0",
        node(&fixture.repository, &contact)
    ))
    .acting_as(&fixture.manager)
    .await
    .assert_conflict();
    app.delete(format!(
        "{}?children=remove&held=1",
        node(&fixture.repository, &contact)
    ))
    .acting_as(&fixture.manager)
    .await
    .assert_redirect();

    assert_eq!(outline(&schema_of(&fixture.repository).await?), "Name");

    app.delete(node(&fixture.repository, &name))
        .acting_as(&fixture.manager)
        .await
        .assert_redirect();
    app.delete(node(&fixture.repository, &name))
        .acting_as(&fixture.manager)
        .await
        .assert_not_found();

    assert_eq!(schema_of(&fixture.repository).await?, []);

    Ok(())
}

#[laravel::test]
async fn what_is_wrong_with_a_node_is_said_in_the_words_of_its_form(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({
            "kind": "choice",
            "label": "Status",
            "max_length": 0,
            "min": "low",
            "options": [{ "label": "Single" }, { "label": "", "value": "v".repeat(201) }],
        }))
        .await
        .assert_invalid_messages(&[
            ("max_length", "The maximum length field"),
            ("min", "The minimum field"),
            ("options.1.label", "The label field is required."),
            ("options.1.value", "The value field"),
        ]);

    Ok(())
}

#[laravel::test]
async fn a_node_is_for_whom_its_form_says_as_far_as_the_schema_lets_it(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let assessment = add(
        &app,
        &fixture,
        json!({ "kind": "section", "label": "Assessment", "audience": "reviewers" }),
    )
    .await?;
    add(
        &app,
        &fixture,
        json!({ "kind": "integer", "label": "Score", "audience": "everyone", "parent": assessment }),
    )
    .await?;
    let name = add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Name", "after": assessment }),
    )
    .await?;

    // Left unsaid, who a node is for stays as it is.
    app.put(node_seen(&fixture.repository, &assessment, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "section", "label": "Review" }))
        .await
        .assert_redirect();

    let schema = schema_of(&fixture.repository).await?;

    assert_eq!(outline(&schema), "Review[Score] Name");
    assert_eq!(schema[0].attributes.audience, Audience::Reviewers);
    assert_eq!(schema[0].children[0].attributes.audience, Audience::Reviewers);
    assert_eq!(schema[1].attributes.audience, Audience::Everyone);

    publish(&mut fixture).await?;

    // The page is told which nodes were published for the reviewers, and so stay theirs.
    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_inertia()
        .has_count("kept_to_reviewers", 2)
        .equals("kept_to_reviewers.0", assessment.as_str());

    app.put(node_seen(&fixture.repository, &assessment, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "section", "label": "Review", "audience": "everyone" }))
        .await
        .assert_invalid(&["audience"]);
    app.put(node_seen(&fixture.repository, &name, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Name", "audience": "reviewers" }))
        .await
        .assert_redirect();

    assert_eq!(
        schema_of(&fixture.repository).await?[1].attributes.audience,
        Audience::Reviewers
    );

    Ok(())
}

/// The condition of the node, as it is written.
async fn condition_of(repository: &Repository, index: usize) -> laravel::Result<serde_json::Value> {
    Ok(json!(schema_of(repository).await?[index].attributes.condition))
}

#[laravel::test]
async fn a_node_is_given_a_condition_which_it_keeps_until_told_otherwise(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let age = add(&app, &fixture, json!({ "kind": "integer", "label": "Age" })).await?;
    let adult = json!([">=", format!("node:{age}"), 18]);
    let notes = add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Notes", "after": age.as_str(), "condition": adult }),
    )
    .await?;
    let save = |edits: u32, node: serde_json::Value| {
        app.put(node_seen(&fixture.repository, &notes, edits))
            .acting_as(&fixture.manager)
            .json(node)
    };

    assert_eq!(condition_of(&fixture.repository, 1).await?, adult);

    // A form that leaves the condition out changes the rest.
    save(0, json!({ "kind": "text", "label": "Remarks" }))
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let schema = schema_of(&fixture.repository).await?;

    assert_eq!(schema[1].attributes.label, "Remarks");
    assert_eq!(json!(schema[1].attributes.condition), adult);

    // A condition in the making is one.
    let minor = json!(["or", ["<", format!("node:{age}"), 18], [null, null]]);

    save(1, json!({ "kind": "text", "label": "Remarks", "condition": minor }))
        .await
        .assert_redirect();

    assert_eq!(condition_of(&fixture.repository, 1).await?, minor);

    save(2, json!({ "kind": "text", "label": "Remarks", "condition": null }))
        .await
        .assert_redirect();

    assert_eq!(condition_of(&fixture.repository, 1).await?, json!(null));

    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("issues", 0)
        .missing("nodes.1.condition");

    Ok(())
}

#[laravel::test]
async fn what_a_condition_cannot_be_goes_back_to_the_form(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let age = add(&app, &fixture, json!({ "kind": "integer", "label": "Age" })).await?;
    let notes = add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Notes", "after": age.as_str() }),
    )
    .await?;
    let source = format!("node:{age}");
    let saved_with = |condition: serde_json::Value| {
        app.put(node_seen(&fixture.repository, &notes, 0))
            .acting_as(&fixture.manager)
            .json(json!({ "kind": "text", "label": "Notes", "condition": condition }))
    };

    saved_with(json!({ "and": [] }))
        .await
        .assert_invalid_messages(&[("condition", "written as a list")]);
    saved_with(json!(["or", [">", source, 1], ["~", source, 1]]))
        .await
        .assert_invalid_messages(&[("condition", "See `/2/0`.")]);

    // A rule on its own is the first one.
    saved_with(json!(["blank?", format!("node:{notes}")]))
        .await
        .assert_invalid_messages(&[("condition.0", "not a field the element can depend on")]);
    saved_with(json!([
        "or",
        [null, null],
        ["includes", source, 1],
        [">", source, "18"]
    ]))
    .await
    .assert_invalid_messages(&[
        ("condition.1", "not one its source takes"),
        ("condition.2", "not one its source can have"),
    ]);

    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Welcome", "condition": ["present?", source] }))
        .await
        .assert_invalid(&["condition.0"]);

    assert_eq!(outline(&schema_of(&fixture.repository).await?), "Age Notes");
    assert_eq!(condition_of(&fixture.repository, 1).await?, json!(null));

    Ok(())
}

#[laravel::test]
async fn a_change_that_leaves_conditions_to_complete_says_so(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let age = add(&app, &fixture, json!({ "kind": "integer", "label": "Age" })).await?;
    let adult = json!([">=", format!("node:{age}"), 18]);
    let notes = add(
        &app,
        &fixture,
        json!({ "kind": "text", "label": "Notes", "after": age.as_str(), "condition": adult }),
    )
    .await?;

    // A text is not compared to a number.
    app.put(node_seen(&fixture.repository, &age, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Age" }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::NodeUpdatedConditionsIncomplete)
        .has_count("issues", 1)
        .equals("issues.0.issue", "incomplete_condition")
        .equals("issues.0.id", notes.as_str())
        .equals("issues.0.label", "Notes")
        .equals("nodes.0.children.1.condition.0", serde_json::Value::Null)
        .equals("nodes.0.children.1.condition.1", format!("node:{age}"));

    // The node changed with its source: a form that opened it before doesn't save it as it was.
    app.put(node_seen(&fixture.repository, &notes, 0))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Notes" }))
        .await
        .assert_invalid_messages(&[("node", "has been changed")]);

    let answered = json!(["present?", format!("node:{age}")]);

    app.put(node_seen(&fixture.repository, &notes, 1))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Notes", "condition": answered }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::NodeUpdated)
        .has_count("issues", 0);

    app.put(position(&fixture.repository, &age))
        .acting_as(&fixture.manager)
        .json(json!({ "parent": PAGE, "after": notes }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::NodeMovedConditionsIncomplete)
        .has_count("issues", 1);

    assert_eq!(condition_of(&fixture.repository, 0).await?, json!(["present?", null]));

    app.put(position(&fixture.repository, &age))
        .acting_as(&fixture.manager)
        .json(json!({ "parent": PAGE }))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::NodeMoved);
    app.put(node_seen(&fixture.repository, &notes, 3))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "text", "label": "Notes", "condition": answered }))
        .await
        .assert_redirect();

    app.delete(node(&fixture.repository, &age))
        .acting_as(&fixture.manager)
        .follow_redirects()
        .await
        .assert_ok()
        .assert_inertia()
        .flash("notice", Notice::NodeRemovedConditionsIncomplete)
        .has_count("nodes.0.children", 1)
        .has_count("issues", 1);

    assert_eq!(condition_of(&fixture.repository, 0).await?, json!(["present?", null]));

    Ok(())
}

#[laravel::test]
async fn the_schema_comes_with_what_its_conditions_can_be(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    app.get(format!("/repositories/{}/schema", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("conditions.max_rules", 20)
        .has_count("conditions.fields", 9)
        .equals("conditions.fields.0.type", "text")
        .equals("conditions.fields.0.value_type", "text")
        .equals("conditions.fields.0.operators", json!(["blank?", "present?"]))
        .equals("conditions.fields.2.type", "integer")
        .equals("conditions.fields.2.value_type", "number")
        .equals("conditions.fields.2.operators.0", "=")
        .has_count("conditions.operators", 12)
        .equals(
            "conditions.operators.0",
            json!({ "operator": "=", "min_values": 1, "max_values": 1 }),
        )
        .equals(
            "conditions.operators.6",
            json!({ "operator": "in", "min_values": 1, "max_values": 100 }),
        )
        .equals(
            "conditions.operators.10",
            json!({ "operator": "blank?", "min_values": 0, "max_values": 0 }),
        );

    Ok(())
}
