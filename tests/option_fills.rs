use app::http::Notice;
use app::http::handlers::repositories::schema;
use app::models::schema::condition::Value;
use app::models::schema::{
    Audience, Change, ChoiceOption, ChoiceOptions, Fill, FillColumn, MAX_CELL, Node, NodeAttributes, NodeId, NodeKind,
    NodeType, Position, PropertyChange, Schema, SchemaError, SchemaIssue, SetVersion, Values,
};
use app::models::{OptionSet, Organization, Repository, User, UserAgent};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::json;

use crate::support;

use support::{PAGE, blank, on_page};

const TOWNS: &str = "Town;Code;Inhabitants;Since\n\
                     Paris;75;2 133 111;01/03/1850\n\
                     Lyon;69;522 250;n/a\n\
                     Nice;06;;12/10/1860\n";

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

fn nodes(repository: &Repository) -> String {
    format!("/repositories/{}/nodes", repository.id)
}

/// Where a node is added first on the page.
fn on_the_page(repository: &Repository) -> String {
    format!("{}?parent={PAGE}", nodes(repository))
}

async fn draft(repository: &Repository) -> laravel::Result<Schema> {
    Ok(repository.draft_revision().first_or_fail().await?.schema)
}

/// Adds a node first in the form, or after another one, and gives its id.
async fn add_node(
    app: &Application,
    fixture: &Fixture,
    after: Option<&NodeId>,
    node: serde_json::Value,
) -> laravel::Result<NodeId> {
    let before = draft(&fixture.repository).await?;
    let place = after.map(|after| format!("&after={after}")).unwrap_or_default();

    app.post(format!("{}{place}", on_the_page(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(node)
        .await
        .assert_redirect_to_route(schema::show, &fixture.repository);

    let schema = draft(&fixture.repository).await?;
    let added = on_page(&schema).iter().find(|node| before.node(&node.id).is_none());

    Ok(added.expect("the node that was added").id.clone())
}

async fn save(
    app: &Application,
    fixture: &Fixture,
    node: &NodeId,
    sent: serde_json::Value,
) -> laravel::Result<TestResponse> {
    let edits = draft(&fixture.repository).await?.node(node).expect("the node").edits;

    Ok(app
        .put(format!("{}/{node}?edits={edits}", nodes(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(sent)
        .await)
}

/// Imports the text as a file whose first columns have the labels and the values, and others what
/// fills in the fields.
async fn import(app: &Application, fixture: &Fixture, text: &str, fills: &[(usize, &NodeId)]) -> TestResponse {
    let mut fields = vec![
        ("label_column".to_owned(), "0".to_owned()),
        ("value_column".to_owned(), "1".to_owned()),
        ("has_header".to_owned(), "true".to_owned()),
    ];

    for (place, (column, node)) in fills.iter().enumerate() {
        fields.push((format!("fills[{place}][column]"), column.to_string()));
        fields.push((format!("fills[{place}][node]"), node.to_string()));
    }

    app.post(format!("/repositories/{}/option-imports", fixture.repository.id))
        .acting_as(&fixture.manager)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(text.as_bytes().to_vec(), "towns.csv"))
        .form(fields)
        .await
}

fn id_of(import: &TestResponse) -> String {
    import.json()["id"].as_str().expect("the id of the import").to_owned()
}

/// What picking each option of the choice fills the field in with, by the label of the option.
async fn filled_by(node: &Node, field: &NodeId) -> laravel::Result<Vec<(String, Option<String>)>> {
    let options = node.attributes.kind.options().expect("a choice");
    let mut filled = Vec::new();

    for option in OptionSet::options_of(options).await? {
        let cells = OptionSet::cells_of(options, &option.id).await?;

        filled.push((option.label, cells.get(field).map(str::to_owned)));
    }

    Ok(filled)
}

fn cells(filled: &[(String, Option<String>)]) -> Vec<(&str, Option<&str>)> {
    filled
        .iter()
        .map(|(label, cell)| (label.as_str(), cell.as_deref()))
        .collect()
}

/// Adds a choice that takes the options of the text, as `import` reads them, once it had too many to
/// list them: an option set keeps them, however few they are.
async fn add_with_set(
    app: &Application,
    fixture: &Fixture,
    label: &str,
    text: &str,
    fills: &[(usize, &NodeId)],
) -> laravel::Result<NodeId> {
    let many: String = (1..=101).map(|number| format!("Place {number};p{number}\n")).collect();
    let many = import(app, fixture, &format!("Place;Code\n{many}"), &[]).await;
    let taking = |import: &TestResponse| json!({ "kind": "choice", "label": label, "import": id_of(import) });
    let choice = add_node(app, fixture, None, taking(&many)).await?;

    let imported = import(app, fixture, text, fills).await;
    save(app, fixture, &choice, taking(&imported)).await?.assert_redirect();

    Ok(choice)
}

/// A form that asks for a town, then for its inhabitants and since when it is one, which the
/// town fills in. An option set keeps the towns.
struct Towns {
    town: NodeId,
    inhabitants: NodeId,
    since: NodeId,
}

async fn towns(app: &Application, fixture: &Fixture) -> laravel::Result<Towns> {
    let since = add_node(app, fixture, None, json!({ "kind": "date", "label": "Since" })).await?;
    let inhabitants = add_node(app, fixture, None, json!({ "kind": "integer", "label": "Inhabitants" })).await?;
    let town = add_with_set(app, fixture, "Town", TOWNS, &[(2, &inhabitants), (3, &since)]).await?;

    Ok(Towns {
        town,
        inhabitants,
        since,
    })
}

#[test]
fn a_cell_is_read_as_the_type_of_the_field_it_fills_in() {
    let number = |number: f64| Some(Value::Number(number));
    let text = |text: &str| Some(Value::Text(text.to_owned()));

    for (cell, integer, float) in [
        ("42", number(42.0), number(42.0)),
        (" -7 ", number(-7.0), number(-7.0)),
        ("2\u{202f}133\u{a0}111", number(2_133_111.0), number(2_133_111.0)),
        ("1 234,5", None, number(1234.5)),
        ("1,234", None, number(1.234)),
        ("12.50", None, number(12.5)),
        // More decimals than a number keeps, and more digits than it holds exactly.
        ("48.8566", None, None),
        ("99999999999999999", None, None),
        ("12 34", None, None),
        ("1,234.56", None, None),
        ("35 €", None, None),
        ("1e3", None, None),
        ("NaN", None, None),
        ("", None, None),
    ] {
        assert_eq!(NodeType::Integer.read(cell), integer, "{cell}");
        assert_eq!(NodeType::Float.read(cell), float, "{cell}");
    }

    let day = date(2026, 4, 3);

    for (cell, on, at) in [
        ("2026-04-03", Some(day), Some(day.at(0, 0, 0, 0))),
        ("03/04/2026", Some(day), Some(day.at(0, 0, 0, 0))),
        ("3.4.2026", Some(day), Some(day.at(0, 0, 0, 0))),
        ("03/04/2026 14:30", None, Some(day.at(14, 30, 0, 0))),
        ("2026-04-03T14:30:59", None, Some(day.at(14, 30, 0, 0))),
        ("2026-04-03 00:00", Some(day), Some(day.at(0, 0, 0, 0))),
        ("04/13/2026", None, None),
        ("03/04/26", None, None),
        ("2026-04", None, None),
        ("2026-04-03 2 pm", None, None),
        ("-", None, None),
    ] {
        assert_eq!(NodeType::Date.read(cell), on.map(Value::Date), "{cell}");
        assert_eq!(NodeType::DateTime.read(cell), at.map(Value::DateTime), "{cell}");
    }

    for (cell, boolean) in [
        ("TRUE", Some(true)),
        ("Oui", Some(true)),
        ("1", Some(true)),
        ("faux", Some(false)),
        ("no", Some(false)),
        ("maybe", None),
    ] {
        assert_eq!(NodeType::Boolean.read(cell), boolean.map(Value::Boolean), "{cell}");
    }

    assert_eq!(NodeType::Text.read("12 rue\nde la Paix"), text("12 rue de la Paix"));
    assert_eq!(
        NodeType::TextLong.read("12 rue\nde la Paix"),
        text("12 rue\nde la Paix")
    );
    assert_eq!(NodeType::Text.read(&"é".repeat(MAX_CELL)), text(&"é".repeat(MAX_CELL)));
    assert_eq!(NodeType::Text.read(&"é".repeat(MAX_CELL + 1)), None);
    assert_eq!(NodeType::Text.read("Pa\u{202e}ris"), None);
    assert_eq!(NodeType::Choice.read("Paris"), None);
}

fn field(label: &str, audience: Audience, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience,
        read_only: false,
        condition: None,
        kind,
    }
}

fn text(label: &str) -> NodeAttributes {
    let kind = NodeKind::Text {
        required: false,
        max_length: None,
    };

    field(label, Audience::Everyone, kind)
}

/// Options that an option set keeps, and that fill in the fields.
fn filling(fields: &[&NodeId]) -> ChoiceOptions {
    let set = SetVersion {
        option_set_id: Uuid::from_bytes([7; 16]),
        version: 1,
    };
    let fills = (2..).zip(fields).map(|(column, field)| Fill {
        node: (*field).clone(),
        column: Some(FillColumn {
            index: column,
            header: None,
        }),
    });

    set.filling(fills.collect())
}

fn choice(audience: Audience, fields: &[&NodeId]) -> NodeAttributes {
    let options = filling(fields);

    field(
        "Town",
        audience,
        NodeKind::Choice {
            required: false,
            options,
        },
    )
}

/// On the page, unless it is in another node.
fn at(parent: Option<&NodeId>, after: Option<&NodeId>) -> Position {
    Position {
        parent: Some(parent.cloned().unwrap_or_else(support::page)),
        after: after.cloned(),
    }
}

fn fills_of(schema: &Schema, choice: &NodeId) -> Vec<NodeId> {
    let fills = schema.node(choice).expect("the choice").fills();

    fills.iter().map(|fill| fill.node.clone()).collect()
}

#[test]
fn a_choice_fills_in_the_fields_after_it_that_are_asked_as_often() -> Result<(), SchemaError> {
    let everyone = Audience::Everyone;
    let mut schema = blank();
    let before = schema.add_node(text("Before"), at(None, None))?;
    let after = schema.add_node(text("After"), at(None, Some(&before)))?;
    let repetition = schema.add_node(field("Stays", everyone, NodeKind::Repetition), at(None, Some(&after)))?;
    let repeated = schema.add_node(text("Repeated"), at(Some(&repetition), None))?;
    let last = schema.add_node(text("Last"), at(None, Some(&repetition)))?;
    let refused = |label: &str| SchemaError::CantBeFilledIn(label.to_owned());

    let top = at(None, Some(&before));
    let add = |choice: NodeAttributes, place: &Position| schema.clone().add_node(choice, place.clone()).map(|_| ());

    assert_eq!(add(choice(everyone, &[&after, &last]), &top), Ok(()));
    assert_eq!(add(choice(everyone, &[&before]), &top), Err(refused("Before")));
    assert_eq!(add(choice(everyone, &[&repeated]), &top), Err(refused("Repeated")));
    assert_eq!(add(choice(everyone, &[&repetition]), &top), Err(refused("Stays")));

    // A choice of a repetition fills in the row it is in, and nothing past it.
    let row = at(Some(&repetition), None);

    assert_eq!(add(choice(everyone, &[&repeated]), &row), Ok(()));
    assert_eq!(add(choice(everyone, &[&last]), &row), Err(refused("Last")));

    // What the reviewers pick says nothing to the applicants.
    assert_eq!(add(choice(Audience::Reviewers, &[&after]), &top), Err(refused("After")));

    let several = NodeKind::ChoiceList {
        required: false,
        options: filling(&[&after]),
    };

    assert_eq!(
        add(field("Towns", everyone, several), &top),
        Err(SchemaError::FillsFromSeveralOptions)
    );

    // A field is filled in by one choice at most.
    schema.add_node(choice(everyone, &[&after]), top.clone())?;

    assert_eq!(
        schema.add_node(choice(everyone, &[&after]), top),
        Err(SchemaError::AlreadyFilledIn("After".to_owned()))
    );

    Ok(())
}

#[test]
fn a_choice_no_longer_fills_in_what_a_change_puts_out_of_its_reach() -> Result<(), SchemaError> {
    let mut schema = blank();
    let last = schema.add_node(text("Last"), at(None, None))?;
    let first = schema.add_node(text("First"), at(None, None))?;
    let town = schema.add_node(choice(Audience::Everyone, &[&first, &last]), at(None, None))?;

    let mut moved = schema.clone();
    moved.move_node(&town, at(None, Some(&first)))?;

    assert_eq!(fills_of(&moved, &town), std::slice::from_ref(&last));
    // A form that was opened before would bring the choice back as it was.
    assert_eq!(moved.node(&town).map(|node| node.edits), Some(1));

    let mut removed = schema.clone();
    removed.remove_node(&last, Default::default())?;

    assert_eq!(fills_of(&removed, &town), std::slice::from_ref(&first));

    let mut retyped = schema.clone();
    let number = NodeKind::Integer {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit: None,
    };
    retyped.update_node(&first, field("First", Audience::Everyone, number), None)?;
    let several = NodeKind::ChoiceList {
        required: false,
        options: filling(&[&first, &last]),
    };

    assert_eq!(fills_of(&retyped, &town), [first.clone(), last]);

    retyped.update_node(&town, field("Towns", Audience::Everyone, several), None)?;

    assert!(fills_of(&retyped, &town).is_empty());

    // What a choice fills in is told apart from its options, which are the same.
    let diff = schema.diff(&moved);
    let [change] = diff.changes() else {
        panic!("one node changed");
    };
    let app::models::schema::Change::Changed { properties, .. } = &change.change else {
        panic!("the choice was there");
    };

    assert_eq!(
        *properties,
        [PropertyChange::Unfilled {
            id: first,
            label: "First".to_owned()
        }]
    );

    Ok(())
}

#[laravel::test]
async fn a_choice_fills_in_fields_from_the_columns_of_its_import(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let since = add_node(&app, &fixture, None, json!({ "kind": "date", "label": "Since" })).await?;
    let inhabitants = add_node(
        &app,
        &fixture,
        None,
        json!({ "kind": "integer", "label": "Inhabitants" }),
    )
    .await?;

    let imported = import(&app, &fixture, TOWNS, &[(2, &inhabitants), (3, &since)]).await;
    imported.assert_json_path(
        "fills",
        json!([
            { "node": inhabitants, "column": { "index": 2, "header": "Inhabitants" }, "unread": 0 },
            { "node": since, "column": { "index": 3, "header": "Since" }, "unread": 1 },
        ]),
    );

    let town = json!({ "kind": "choice", "label": "Town", "import": id_of(&imported) });
    let town = add_node(&app, &fixture, None, town).await?;
    let schema = draft(&fixture.repository).await?;
    let town = schema.node(&town).expect("the choice");

    // The choice lists the options, as their form would have them.
    assert!(town.attributes.kind.inline_options().is_some());
    assert_eq!(OptionSet::query().count().await?, 0);
    assert_eq!(fills_of(&schema, &town.id), [inhabitants.clone(), since.clone()]);
    assert_eq!(
        cells(&filled_by(town, &inhabitants).await?),
        [("Paris", Some("2133111")), ("Lyon", Some("522250")), ("Nice", None)]
    );
    // What can't be read is left out, as whoever imported them was told.
    assert_eq!(
        cells(&filled_by(town, &since).await?),
        [
            ("Paris", Some("1850-03-01")),
            ("Lyon", None),
            ("Nice", Some("1860-10-12"))
        ]
    );

    Ok(())
}

#[laravel::test]
async fn an_import_keeps_or_replaces_what_the_options_fill_in(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Towns {
        town,
        inhabitants,
        since,
    } = towns(&app, &fixture).await?;
    let choice = |import: &TestResponse, mode: &str| json!({ "kind": "choice", "label": "Town", "import": id_of(import), "import_mode": mode });

    // One that fills in nothing says nothing of what the options it matches do.
    let labels = import(&app, &fixture, "Town;Code\nLyon;69\nParis;75\nLille;59\n", &[]).await;
    save(&app, &fixture, &town, choice(&labels, "replace"))
        .await?
        .assert_redirect();

    let schema = draft(&fixture.repository).await?;

    assert_eq!(fills_of(&schema, &town), [inhabitants.clone(), since.clone()]);
    assert_eq!(
        cells(&filled_by(schema.node(&town).expect("the choice"), &inhabitants).await?),
        [("Lyon", Some("522 250")), ("Paris", Some("2 133 111")), ("Lille", None)]
    );

    // One that adds options leaves those there are as they are.
    let more = import(
        &app,
        &fixture,
        "Town;Code;People\nLyon;69;1\nBrest;29;139 619\n",
        &[(2, &inhabitants)],
    )
    .await;
    save(&app, &fixture, &town, choice(&more, "add"))
        .await?
        .assert_redirect();

    let schema = draft(&fixture.repository).await?;

    assert_eq!(fills_of(&schema, &town), [inhabitants.clone(), since.clone()]);
    assert_eq!(
        cells(&filled_by(schema.node(&town).expect("the choice"), &inhabitants).await?),
        [
            ("Lyon", Some("522 250")),
            ("Paris", Some("2 133 111")),
            ("Lille", None),
            ("Brest", Some("139 619"))
        ]
    );

    // One that replaces them has the last word.
    let others = import(
        &app,
        &fixture,
        "Town;Code;People\nLyon;69;1\nParis;75;2\n",
        &[(2, &inhabitants)],
    )
    .await;
    save(&app, &fixture, &town, choice(&others, "replace"))
        .await?
        .assert_redirect();

    let schema = draft(&fixture.repository).await?;

    assert_eq!(fills_of(&schema, &town), std::slice::from_ref(&inhabitants));
    assert_eq!(
        cells(&filled_by(schema.node(&town).expect("the choice"), &inhabitants).await?),
        [("Lyon", Some("1")), ("Paris", Some("2"))]
    );

    Ok(())
}

#[laravel::test]
async fn a_change_that_has_a_choice_fill_in_less_says_so(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Towns {
        town,
        inhabitants,
        since,
    } = towns(&app, &fixture).await?;
    let page = draft(&fixture.repository).await?.nodes()[0].id.clone();
    let put = async |node: &NodeId, after: Option<&NodeId>| {
        app.put(format!("{}/{node}/position", nodes(&fixture.repository)))
            .acting_as(&fixture.manager)
            .json(json!({ "parent": page, "after": after }))
            .follow_redirects()
            .await
    };

    put(&since, Some(&town))
        .await
        .assert_inertia()
        .flash("notice", Notice::NodeMoved);
    put(&since, None).await.assert_inertia().flash(
        "notice",
        json!({
            "message": "The element has been moved. A choice no longer fills in a field that it filled in. Change its options to have it do so again.",
            "is_refusal": false,
        }),
    );
    // It doesn't come back with the field.
    put(&since, Some(&town))
        .await
        .assert_inertia()
        .flash("notice", Notice::NodeMoved);
    assert_eq!(
        fills_of(&draft(&fixture.repository).await?, &town),
        std::slice::from_ref(&inhabitants)
    );

    // One that is told to stop isn't news, nor is one that goes with its field.
    let removed = json!({ "kind": "choice", "label": "Town", "removed_fills": [inhabitants] });
    let edits = draft(&fixture.repository).await?.node(&town).expect("the node").edits;
    app.put(format!("{}/{town}?edits={edits}", nodes(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(removed)
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("notice", Notice::NodeUpdated);

    Ok(())
}

#[laravel::test]
async fn the_editor_is_told_what_a_former_choice_goes_back_to_filling_in(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Towns {
        town,
        inhabitants,
        since,
    } = towns(&app, &fixture).await?;
    let manager = fixture.manager.clone();
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    save(&app, &fixture, &town, json!({ "kind": "text", "label": "Town" }))
        .await?
        .assert_redirect();

    app.get(route!(schema::show, &fixture.repository)?)
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals(&format!("published_fills.{town}.0.node"), inhabitants.as_str())
        .equals(&format!("published_fills.{town}.1.node"), since.as_str());

    Ok(())
}

#[laravel::test]
async fn a_field_that_is_filled_in_again_takes_nothing_from_when_it_last_was(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Towns {
        town,
        inhabitants,
        since,
    } = towns(&app, &fixture).await?;
    let manager = fixture.manager.clone();
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;
    let published = draft(&fixture.repository).await?;

    let removed = json!({ "kind": "choice", "label": "Town", "removed_fills": [inhabitants] });
    save(&app, &fixture, &town, removed).await?.assert_redirect();

    let more = import(
        &app,
        &fixture,
        "Town;Code;People\nBrest;29;139 619\n",
        &[(2, &inhabitants)],
    )
    .await;
    let added = json!({ "kind": "choice", "label": "Town", "import": id_of(&more), "import_mode": "add" });
    save(&app, &fixture, &town, added).await?.assert_redirect();

    let schema = draft(&fixture.repository).await?;
    let choice = schema.node(&town).expect("the choice");

    assert_eq!(fills_of(&schema, &town), [since.clone(), inhabitants.clone()]);
    assert_eq!(
        cells(&filled_by(choice, &inhabitants).await?),
        [
            ("Paris", None),
            ("Lyon", None),
            ("Nice", None),
            ("Brest", Some("139 619"))
        ]
    );
    // What they still filled in stays, as does what the published revision fills in.
    assert_eq!(
        cells(&filled_by(choice, &since).await?)[0],
        ("Paris", Some("01/03/1850"))
    );
    assert_eq!(
        cells(&filled_by(published.node(&town).expect("the choice"), &inhabitants).await?)[0],
        ("Paris", Some("2 133 111"))
    );

    Ok(())
}

#[laravel::test]
async fn an_option_that_is_changed_still_fills_in_what_it_did(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Towns {
        town,
        inhabitants,
        since,
    } = towns(&app, &fixture).await?;
    let schema = draft(&fixture.repository).await?;
    let options = schema
        .node(&town)
        .and_then(|node| node.attributes.kind.options())
        .expect("options");
    let paris = OptionSet::options_of(options).await?.remove(0);

    save(
        &app,
        &fixture,
        &town,
        json!({
            "kind": "choice",
            "label": "Town",
            "changed_options": [{ "id": paris.id, "label": "Paris, France", "value": "75" }],
            "removed_fills": [since],
        }),
    )
    .await?
    .assert_redirect();

    let schema = draft(&fixture.repository).await?;
    let choice = schema.node(&town).expect("the choice");

    assert_eq!(fills_of(&schema, &town), std::slice::from_ref(&inhabitants));
    assert_eq!(
        cells(&filled_by(choice, &inhabitants).await?)[0],
        ("Paris, France", Some("2 133 111"))
    );
    assert!(filled_by(choice, &since).await?.iter().all(|(_, cell)| cell.is_none()));

    Ok(())
}

#[laravel::test]
async fn publishing_tells_what_the_options_fill_in_otherwise(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Towns { town, inhabitants, .. } = towns(&app, &fixture).await?;
    let manager = fixture.manager.clone();
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;
    let published = draft(&fixture.repository).await?;

    let recount = TOWNS.replace("522 250", "519 127").replace("Since", "Date");
    let email = add_node(&app, &fixture, Some(&town), json!({ "kind": "text", "label": "Notes" })).await?;
    let recount = import(&app, &fixture, &recount, &[(2, &inhabitants), (3, &email)]).await;
    save(
        &app,
        &fixture,
        &town,
        json!({ "kind": "choice", "label": "Town", "import": id_of(&recount) }),
    )
    .await?
    .assert_redirect();

    let publication = fixture.repository.publication().await?;
    let change = publication.changes.changes().iter().find(|change| change.id == town);
    let Some(app::models::schema::Change::Changed { properties, .. }) = change.map(|change| &change.change) else {
        panic!("the choice changed");
    };

    let [refilled, filled, unfilled] = properties.as_slice() else {
        panic!("three things changed: {properties:?}");
    };

    assert_eq!(
        *refilled,
        PropertyChange::OptionFills {
            label: "Lyon".to_owned()
        }
    );
    assert_eq!(
        *filled,
        PropertyChange::Filled {
            id: email,
            label: "Notes".to_owned(),
            header: Some("Date".to_owned())
        }
    );
    assert!(matches!(unfilled, PropertyChange::Unfilled { label, .. } if label == "Since"));

    // The revision that was published fills in what it did.
    assert_eq!(
        cells(&filled_by(published.node(&town).expect("the choice"), &inhabitants).await?)[1],
        ("Lyon", Some("522 250"))
    );

    Ok(())
}

#[laravel::test]
async fn what_an_import_cant_fill_in_is_refused(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let section = add_node(&app, &fixture, None, json!({ "kind": "section", "label": "Place" })).await?;
    let name = add_node(&app, &fixture, None, json!({ "kind": "text", "label": "Name" })).await?;
    let notes = add_node(&app, &fixture, None, json!({ "kind": "text", "label": "Notes" })).await?;
    let gone = NodeId::from("zzzz".to_owned());

    for fills in [
        vec![(2, &section)],
        vec![(2, &gone)],
        vec![(2, &name), (3, &name)],
        vec![(2, &name), (2, &notes)],
    ] {
        import(&app, &fixture, TOWNS, &fills).await.assert_invalid(&["fills"]);
    }
    import(&app, &fixture, TOWNS, &[(9, &name)])
        .await
        .assert_invalid(&["file"]);

    assert_eq!(OptionSet::query().count().await?, 0);

    // Where the choice is only tells once it is saved: here, after the field.
    let imported = import(&app, &fixture, TOWNS, &[(2, &name)]).await;

    app.post(format!("{}&after={name}", on_the_page(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({ "kind": "choice", "label": "Town", "import": id_of(&imported) }))
        .await
        .assert_invalid(&["import"]);

    Ok(())
}

#[laravel::test]
async fn an_applicant_is_sent_whole_the_option_sets_that_have_few_options(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Towns { town, .. } = towns(&app, &fixture).await?;
    // One option more than the page shows whole, filling a field of its own.
    let houses = add_node(&app, &fixture, None, json!({ "kind": "integer", "label": "Houses" })).await?;
    let many: String = (1..=8).map(|number| format!("Hamlet {number};{number};1\n")).collect();
    let many = format!("Hamlet;Code;Houses\n{many}");
    let hamlet = add_with_set(&app, &fixture, "Hamlet", &many, &[(2, &houses)]).await?;

    fixture
        .repository
        .publish(&fixture.manager, &UserAgent::new("Firefox"))
        .await?;
    let owner = User::factory().create().await?;
    let application = app::models::Application::start(&fixture.repository, &owner).await?;

    app.get(format!("/applications/{}", application.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("form.listed", move |listed: serde_json::Value| {
            let labels: Vec<&str> = listed[town.as_str()]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|option| option["label"].as_str())
                .collect();

            labels == ["Paris", "Lyon", "Nice"] && listed.get(hamlet.as_str()).is_none()
        });

    Ok(())
}

#[laravel::test]
async fn an_applicant_is_not_told_what_a_choice_fills_in(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Towns { town, .. } = towns(&app, &fixture).await?;

    fixture
        .repository
        .publish(&fixture.manager, &UserAgent::new("Firefox"))
        .await?;
    let owner = User::factory().create().await?;
    let application = app::models::Application::start(&fixture.repository, &owner).await?;

    let fills = |nodes: &[Node]| -> Vec<Fill> {
        let town = nodes[0].children.iter().find(|node| node.id == town);

        match town.and_then(|town| town.attributes.kind.options()) {
            Some(ChoiceOptions::OptionSet { fills, .. }) => fills.clone(),
            _ => panic!("the town is a choice of an option set"),
        }
    };
    let schema = application.schema().await?;

    // They may be for the reviewers only.
    assert_eq!(fills(schema.nodes()).len(), 2);
    assert_eq!(fills(&schema.for_everyone()), []);

    Ok(())
}

fn read_only(attributes: NodeAttributes) -> NodeAttributes {
    NodeAttributes {
        read_only: true,
        ..attributes
    }
}

#[test]
fn nothing_is_asked_of_a_read_only_field() -> Result<(), SchemaError> {
    let mut schema = blank();
    let mut add = |attributes| schema.add_node(attributes, at(None, None)).map(|_| ());
    let everyone = Audience::Everyone;
    let date = |past, min| NodeKind::Date {
        required: false,
        past,
        min,
        max: None,
    };

    assert_eq!(add(read_only(text("Region"))), Ok(()));
    assert_eq!(add(read_only(field("Since", everyone, date(false, None)))), Ok(()));
    let switch = NodeKind::Boolean { required: false };
    assert_eq!(add(read_only(field("Coastal", everyone, switch))), Ok(()));

    let several = NodeKind::ChoiceList {
        required: false,
        options: filling(&[]),
    };
    for kind in [NodeKind::Section, several] {
        assert_eq!(
            add(read_only(field("Other", everyone, kind))),
            Err(SchemaError::ReadOnlyType)
        );
    }

    let for_reviewers = NodeAttributes {
        audience: Audience::Reviewers,
        ..text("Region")
    };
    assert_eq!(add(read_only(for_reviewers)), Err(SchemaError::ReadOnlyForReviewers));

    let ruled = [
        NodeKind::Boolean { required: true },
        NodeKind::Text {
            required: false,
            max_length: Some(10),
        },
        NodeKind::Integer {
            required: false,
            positive: true,
            min: None,
            max: None,
            unit: None,
        },
        date(true, None),
        date(false, Some(self::date(2024, 1, 1))),
    ];
    for kind in ruled {
        assert_eq!(
            add(read_only(field("Ruled", everyone, kind))),
            Err(SchemaError::ReadOnlyWithRules)
        );
    }

    Ok(())
}

#[test]
fn a_read_only_field_is_to_be_filled_in_by_a_choice() -> Result<(), SchemaError> {
    let mut schema = blank();
    let region = schema.add_node(read_only(text("Region")), at(None, None))?;
    let note = schema.add_node(text("Note"), at(None, Some(&region)))?;
    let never_filled = |schema: &Schema| {
        schema
            .issues(self::date(2024, 5, 10).at(12, 0, 0, 0))
            .contains(&SchemaIssue::NeverFilled {
                id: region.clone(),
                label: "Region".to_owned(),
            })
    };
    assert!(never_filled(&schema));

    let town = schema.add_node(choice(Audience::Everyone, &[&region, &note]), at(None, None))?;
    assert_eq!(schema.issues(self::date(2024, 5, 10).at(12, 0, 0, 0)), []);

    // The applicants are told of it alone, as nothing else is only the choice's to fill in.
    let told = schema.for_everyone();
    let told: Vec<&Fill> = told[0].children[0].fills().iter().collect();
    assert_eq!(told.iter().map(|fill| &fill.node).collect::<Vec<_>>(), [&region]);

    let mut unfilled = schema.clone();
    unfilled.remove_node(&town, Default::default())?;
    assert!(never_filled(&unfilled));

    // Kept to the reviewers with the section it goes in, it is one of the fields they fill in.
    let section = field("Review", Audience::Reviewers, NodeKind::Section);
    let section = schema.add_node(section, at(None, Some(&note)))?;
    schema.move_node(&region, at(Some(&section), None))?;
    let moved = &schema.node(&region).expect("the field").attributes;
    assert_eq!((moved.audience, moved.read_only), (Audience::Reviewers, false));
    assert_eq!(fills_of(&schema, &town), [region, note]);

    Ok(())
}

#[test]
fn a_field_that_becomes_read_only_is_told() -> Result<(), SchemaError> {
    let mut schema = blank();
    let region = schema.add_node(text("Region"), at(None, None))?;
    let before = schema.clone();
    schema.update_node(&region, read_only(text("Region")), None)?;

    let diff = before.diff(&schema);
    let Change::Changed { properties, .. } = &diff.changes()[0].change else {
        panic!("the field changed");
    };
    assert_eq!(
        properties,
        &[PropertyChange::ReadOnly(Values {
            before: false,
            after: true
        })]
    );

    Ok(())
}

#[laravel::test]
async fn the_editor_makes_a_field_read_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let region = json!({ "kind": "text", "label": "Region", "read_only": true });
    let region = add_node(&app, &fixture, None, region).await?;
    assert!(
        draft(&fixture.repository)
            .await?
            .node(&region)
            .expect("the field")
            .attributes
            .read_only
    );

    let ruled = json!({ "kind": "text", "label": "Region", "read_only": true, "required": true });
    app.post(on_the_page(&fixture.repository))
        .acting_as(&fixture.manager)
        .json(ruled)
        .await
        .assert_invalid(&["read_only"]);

    // Nothing fills it in.
    app.get(format!("/repositories/{}/publication/create", fixture.repository.id))
        .acting_as(&fixture.manager)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("issues.0.issue", "never_filled")
        .equals("can.publish", false);

    Ok(())
}

/// A choice as its form sends it, with the options it lists and the fields they fill in.
fn town(options: serde_json::Value, fills: &[&NodeId]) -> serde_json::Value {
    json!({ "kind": "choice", "label": "Town", "options": options, "fills": fills })
}

/// As `towns`, for a choice that lists its options itself. Lyon has nothing for the date.
async fn listed_towns(app: &Application, fixture: &Fixture) -> laravel::Result<Towns> {
    let since = add_node(app, fixture, None, json!({ "kind": "date", "label": "Since" })).await?;
    let inhabitants = add_node(app, fixture, None, json!({ "kind": "integer", "label": "Inhabitants" })).await?;
    let options = json!([
        { "label": "Paris", "cells": { (inhabitants.as_str()): "2133111", (since.as_str()): "1850-03-01" } },
        { "label": "Lyon", "cells": { (inhabitants.as_str()): "522250", (since.as_str()): "" } },
    ]);
    let town = add_node(app, fixture, None, town(options, &[&inhabitants, &since])).await?;

    Ok(Towns {
        town,
        inhabitants,
        since,
    })
}

/// The options the choice lists as its form sends them back, with what they fill in.
async fn listed_by(repository: &Repository, choice: &NodeId) -> laravel::Result<serde_json::Value> {
    let schema = draft(repository).await?;
    let node = schema.node(choice).expect("the choice");

    Ok(json!(
        node.attributes.kind.inline_options().expect("it lists its options")
    ))
}

#[laravel::test]
async fn a_choice_that_lists_its_options_fills_in_what_is_typed_for_them(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Towns {
        town: id,
        inhabitants,
        since,
    } = listed_towns(&app, &fixture).await?;
    let schema = draft(&fixture.repository).await?;
    let node = schema.node(&id).expect("the choice");

    assert_eq!(fills_of(&schema, &id), [inhabitants.clone(), since.clone()]);
    assert_eq!(
        cells(&filled_by(node, &inhabitants).await?),
        [("Paris", Some("2133111")), ("Lyon", Some("522250"))]
    );
    assert_eq!(
        cells(&filled_by(node, &since).await?),
        [("Paris", Some("1850-03-01")), ("Lyon", None)]
    );

    // What the options have for a field they no longer fill in goes with it.
    let options = listed_by(&fixture.repository, &id).await?;
    save(&app, &fixture, &id, town(options, &[&since]))
        .await?
        .assert_redirect();

    let schema = draft(&fixture.repository).await?;
    assert_eq!(fills_of(&schema, &id), std::slice::from_ref(&since));
    let options = listed_by(&fixture.repository, &id).await?;
    assert_eq!(options[0]["cells"], json!({ (since.as_str()): "1850-03-01" }));
    assert_eq!(options[1].get("cells"), None);

    Ok(())
}

#[test]
fn a_choice_fills_in_a_choice_of_a_single_option() -> Result<(), SchemaError> {
    let everyone = Audience::Everyone;
    let mut schema = blank();
    let wards = || {
        ChoiceOptions::inline(["North", "South"].map(|label| ChoiceOption {
            label: label.to_owned(),
            ..ChoiceOption::default()
        }))
    };
    let one = NodeKind::Choice {
        required: false,
        options: wards(),
    };
    let several = NodeKind::ChoiceList {
        required: false,
        options: wards(),
    };
    let ward = schema.add_node(field("Ward", everyone, one), at(None, None))?;
    let wards = schema.add_node(field("Wards", everyone, several), at(None, Some(&ward)))?;
    let add = |choice: NodeAttributes| schema.clone().add_node(choice, at(None, None)).map(|_| ());

    assert_eq!(add(choice(everyone, &[&ward])), Ok(()));
    // Nothing tells which of the options a cell would name.
    assert_eq!(
        add(choice(everyone, &[&wards])),
        Err(SchemaError::CantBeFilledIn("Wards".to_owned()))
    );

    Ok(())
}

#[laravel::test]
async fn what_the_options_of_a_form_cant_fill_in_is_refused(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let motto = json!({ "kind": "text", "label": "Motto", "max_length": 5 });
    let motto = add_node(&app, &fixture, None, motto).await?;
    let score = add_node(&app, &fixture, None, json!({ "kind": "float", "label": "Score" })).await?;
    let is_big = add_node(&app, &fixture, None, json!({ "kind": "boolean", "label": "Big" })).await?;
    let since = add_node(&app, &fixture, None, json!({ "kind": "date", "label": "Since" })).await?;
    let post = async |url: String, sent: serde_json::Value| {
        app.post(url)
            .acting_as(&fixture.manager)
            .header("accept", "application/json")
            .json(sent)
            .await
    };
    let page = on_the_page(&fixture.repository);

    let options = json!([
        { "label": "Paris", "cells": { (motto.as_str()): "Afloat", (score.as_str()): "9.5", (is_big.as_str()): "yes" } },
        { "label": "Lyon", "cells": { (motto.as_str()): "Lyon", (score.as_str()): "high", (since.as_str()): "Monday" } },
    ]);
    let refused = post(page.clone(), town(options.clone(), &[&motto, &score, &is_big, &since])).await;
    refused.assert_invalid(&[
        format!("options.0.cells.{motto}").as_str(),
        format!("options.1.cells.{score}").as_str(),
        format!("options.1.cells.{since}").as_str(),
    ]);
    let errors = refused.json()["errors"].clone();
    assert_eq!(errors.as_object().map(serde_json::Map::len), Some(3));
    assert_eq!(
        errors[format!("options.0.cells.{motto}")],
        json!(["This can be 5 characters long at most."])
    );

    // A field that comes ahead of the choice, one that is named twice, and several options at once.
    let options = json!([{ "label": "Paris" }]);
    post(format!("{page}&after={motto}"), town(options.clone(), &[&motto]))
        .await
        .assert_invalid(&["fills"]);
    post(page.clone(), town(options.clone(), &[&motto, &motto]))
        .await
        .assert_invalid(&["fills"]);
    let several = json!({ "kind": "choice_list", "label": "Towns", "options": options, "fills": [motto] });
    post(page, several).await.assert_invalid(&["fills"]);

    Ok(())
}

#[laravel::test]
async fn a_choice_that_lists_its_options_loses_what_it_can_no_longer_fill_in(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Towns {
        town,
        inhabitants,
        since,
    } = listed_towns(&app, &fixture).await?;

    // Ahead of the choice, the date is out of its reach.
    let page = draft(&fixture.repository).await?.nodes()[0].id.clone();
    app.put(format!("{}/{since}/position", nodes(&fixture.repository)))
        .acting_as(&fixture.manager)
        .json(json!({ "parent": page, "after": null }))
        .await
        .assert_redirect();

    let schema = draft(&fixture.repository).await?;
    assert_eq!(fills_of(&schema, &town), std::slice::from_ref(&inhabitants));
    let options = listed_by(&fixture.repository, &town).await?;
    assert_eq!(options[0]["cells"], json!({ (inhabitants.as_str()): "2133111" }));

    // A field that takes another type isn't held to what the options have for it.
    save(
        &app,
        &fixture,
        &inhabitants,
        json!({ "kind": "date", "label": "Counted" }),
    )
    .await?
    .assert_redirect();
    assert_eq!(
        fills_of(&draft(&fixture.repository).await?, &town),
        std::slice::from_ref(&inhabitants)
    );

    Ok(())
}

#[laravel::test]
async fn publishing_tells_what_listed_options_fill_in_otherwise(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Towns {
        town: id,
        inhabitants,
        since,
    } = listed_towns(&app, &fixture).await?;
    let manager = fixture.manager.clone();
    fixture.repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    let changed = async || -> laravel::Result<Vec<PropertyChange>> {
        let publication = fixture.repository.publication().await?;
        let change = publication.changes.changes().iter().find(|change| change.id == id);

        match change.map(|change| &change.change) {
            Some(Change::Changed { properties, .. }) => Ok(properties.clone()),
            _ => panic!("the choice changed"),
        }
    };
    let refilled = PropertyChange::OptionFills {
        label: "Lyon".to_owned(),
    };

    let mut options = listed_by(&fixture.repository, &id).await?;
    options[1]["cells"][inhabitants.as_str()] = json!("519127");
    save(&app, &fixture, &id, town(options, &[&inhabitants, &since]))
        .await?
        .assert_redirect();
    assert_eq!(changed().await?, std::slice::from_ref(&refilled));

    // Nor does it take the options for others once they are too many to be listed.
    let hamlets: String = (1..=99).map(|number| format!("Hamlet {number};;;\n")).collect();
    let recount = format!("Town;Code;Inhabitants;Since\nParis;;2133111;1850-03-01\nLyon;;519127;\n{hamlets}");
    let recount = import(&app, &fixture, &recount, &[(2, &inhabitants), (3, &since)]).await;
    let imported = json!({ "kind": "choice", "label": "Town", "import": id_of(&recount) });
    save(&app, &fixture, &id, imported).await?.assert_redirect();
    let schema = draft(&fixture.repository).await?;
    assert!(
        schema
            .node(&id)
            .is_some_and(|node| node.attributes.kind.option_set().is_some())
    );
    let changes = changed().await?;
    let is_added = |change: &&PropertyChange| {
        matches!(
            change,
            PropertyChange::OptionAdded { .. } | PropertyChange::OtherOptions { .. }
        )
    };
    assert_eq!(
        changes.iter().filter(|change| !is_added(change)).collect::<Vec<_>>(),
        [&refilled]
    );

    Ok(())
}

#[laravel::test]
async fn an_applicant_is_not_told_what_listed_options_fill_in(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Towns { town, inhabitants, .. } = listed_towns(&app, &fixture).await?;
    let shown = json!({ "kind": "integer", "label": "Inhabitants", "read_only": true });
    save(&app, &fixture, &inhabitants, shown).await?.assert_redirect();
    fixture
        .repository
        .publish(&fixture.manager, &UserAgent::new("Firefox"))
        .await?;
    let owner = User::factory().create().await?;
    let application = app::models::Application::start(&fixture.repository, &owner).await?;
    let schema = application.schema().await?;
    let paris = schema
        .node(&town)
        .and_then(|node| node.attributes.kind.inline_options())
        .map(|options| options[0].option.id.clone())
        .expect("the options are listed");

    app.put(format!("/applications/{}/answers/{town}", application.id))
        .acting_as(&owner)
        .header("accept", "application/json")
        .json(json!({ "sequence": 0, "value": paris }))
        .await
        .assert_ok()
        .assert_json_path(&format!("filled.{inhabitants}.value.value"), 2_133_111);

    app.get(format!("/applications/{}", application.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("form", move |form: serde_json::Value| {
            let nodes = form["nodes"][0]["children"].as_array().cloned().unwrap_or_default();
            let options = nodes
                .iter()
                .find(|node| node["id"] == town.as_str())
                .map(|node| node["options"].clone())
                .unwrap_or_default();

            // The page only goes by which read-only fields the choice fills in.
            options["fills"] == json!([{ "node": inhabitants, "column": null }])
                && options["items"][0]["label"] == "Paris"
                && !form.to_string().contains("\"cells\"")
        });

    Ok(())
}

#[laravel::test]
async fn an_import_fills_in_from_the_options_a_choice_goes_on_listing(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Towns {
        town: id,
        inhabitants,
        since,
    } = listed_towns(&app, &fixture).await?;
    let motto = json!({ "kind": "text", "label": "Motto", "max_length": 6 });
    let motto = add_node(&app, &fixture, Some(&id), motto).await?;

    // Added to the options of the form, those of the import bring the motto, and leave them the rest.
    let more = "Town;Code;Motto\nNice;;Nicaea\nBrest;;Forward, Brest\n";
    let more = import(&app, &fixture, more, &[(2, &motto)]).await;
    more.assert_json_path("fills.0.unread", 1);
    let mut choice = town(listed_by(&fixture.repository, &id).await?, &[&inhabitants, &since]);
    choice["import"] = json!(id_of(&more));
    choice["import_mode"] = json!("add");
    save(&app, &fixture, &id, choice).await?.assert_redirect();

    let schema = draft(&fixture.repository).await?;
    let node = schema.node(&id).expect("the choice");
    assert!(node.attributes.kind.inline_options().is_some());
    assert_eq!(
        fills_of(&schema, &id),
        [inhabitants.clone(), since.clone(), motto.clone()]
    );
    assert_eq!(
        cells(&filled_by(node, &inhabitants).await?),
        [
            ("Paris", Some("2133111")),
            ("Lyon", Some("522250")),
            ("Nice", None),
            ("Brest", None)
        ]
    );
    assert_eq!(
        cells(&filled_by(node, &motto).await?),
        [
            ("Paris", None),
            ("Lyon", None),
            ("Nice", Some("Nicaea")),
            ("Brest", None)
        ]
    );

    // An option set takes what they fill in along with them, once they are too many.
    let hamlets: String = (1..=100).map(|number| format!("Hamlet {number};{number}\n")).collect();
    let hamlets = import(&app, &fixture, &format!("Hamlet;Code\n{hamlets}"), &[]).await;
    let mut choice = town(
        listed_by(&fixture.repository, &id).await?,
        &[&inhabitants, &since, &motto],
    );
    choice["import"] = json!(id_of(&hamlets));
    choice["import_mode"] = json!("add");
    save(&app, &fixture, &id, choice).await?.assert_redirect();

    let schema = draft(&fixture.repository).await?;
    let node = schema.node(&id).expect("the choice");
    assert!(node.attributes.kind.option_set().is_some());
    assert_eq!(
        cells(&filled_by(node, &inhabitants).await?)[..2],
        [("Paris", Some("2133111")), ("Lyon", Some("522250"))]
    );

    Ok(())
}

/// A choice of wards, the first of which has a value, for the options of another to name.
async fn wards(app: &Application, fixture: &Fixture) -> laravel::Result<NodeId> {
    let options = json!([{ "label": "North", "value": "N" }, { "label": "South" }]);

    add_node(
        app,
        fixture,
        None,
        json!({ "kind": "choice", "label": "Ward", "options": options }),
    )
    .await
}

/// Options that fill in the ward, the last of them with the cell.
fn towns_of(ward: &NodeId, last: &str) -> serde_json::Value {
    json!([
        { "label": "Paris", "cells": { (ward.as_str()): "N" } },
        { "label": "Lyon", "cells": { (ward.as_str()): " South " } },
        { "label": "Nice", "cells": { (ward.as_str()): last } },
    ])
}

#[laravel::test]
async fn what_an_option_has_for_a_choice_has_to_name_one_of_its_options(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let ward = wards(&app, &fixture).await?;
    let north = listed_by(&fixture.repository, &ward).await?[0]["id"].clone();
    let post = async |last: &str| {
        app.post(on_the_page(&fixture.repository))
            .acting_as(&fixture.manager)
            .header("accept", "application/json")
            .json(town(towns_of(&ward, last), &[&ward]))
            .await
    };

    // A value or a label, as it is written, and not an id.
    for unnamed in ["East", "south", north.as_str().expect("an id")] {
        let refused = post(unnamed).await;

        refused.assert_invalid(&[format!("options.2.cells.{ward}").as_str()]);
        assert_eq!(
            refused.json()["errors"],
            json!({
                format!("options.2.cells.{ward}"): ["This has to be the value or the label of one of the options of the field."]
            })
        );
    }

    let town = add_node(&app, &fixture, None, town(towns_of(&ward, ""), &[&ward])).await?;
    let schema = draft(&fixture.repository).await?;

    assert_eq!(fills_of(&schema, &town), std::slice::from_ref(&ward));

    Ok(())
}

#[laravel::test]
async fn a_choice_tells_when_the_options_that_fill_it_in_no_longer_name_its_own(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let ward = wards(&app, &fixture).await?;
    add_node(&app, &fixture, None, town(towns_of(&ward, ""), &[&ward])).await?;
    let listed = listed_by(&fixture.repository, &ward).await?;
    let put = async |options: &serde_json::Value| {
        let edits = draft(&fixture.repository).await?.node(&ward).expect("the ward").edits;
        let response = app
            .put(format!("{}/{ward}?edits={edits}", nodes(&fixture.repository)))
            .acting_as(&fixture.manager)
            .json(json!({ "kind": "choice", "label": "Ward", "options": options }))
            .follow_redirects()
            .await;

        Ok::<_, laravel::Error>(response)
    };

    // The first is still named by its value.
    let mut renamed = listed.clone();
    renamed[0]["label"] = json!("Northside");
    put(&renamed)
        .await?
        .assert_inertia()
        .flash("notice", Notice::NodeUpdated);

    renamed[1]["label"] = json!("Southside");
    put(&renamed).await?.assert_inertia().flash(
        "notice",
        json!({
            "message": "The element has been updated. Options of `Town` no longer fill in this field: they name options that it no longer has. Change them to have them do so again.",
            "is_refusal": false,
        }),
    );

    // It is told once, by the change that did it.
    renamed[0]["label"] = json!("North");
    put(&renamed)
        .await?
        .assert_inertia()
        .flash("notice", Notice::NodeUpdated);

    Ok(())
}

#[laravel::test]
async fn an_import_fills_in_a_choice_with_the_options_its_cells_name(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let ward = wards(&app, &fixture).await?;

    let towns = "Town;Code;Ward\nParis;75;N\nLyon;69;South\nNice;06;East\nBrest;29;\n";
    let imported = import(&app, &fixture, towns, &[(2, &ward)]).await;
    imported.assert_ok().assert_json_path("fills.0.unread", 1);

    let town = json!({ "kind": "choice", "label": "Town", "import": id_of(&imported) });
    let town = add_node(&app, &fixture, None, town).await?;
    let schema = draft(&fixture.repository).await?;

    // What names no option is left out of the options the choice lists, as the import told.
    assert_eq!(fills_of(&schema, &town), std::slice::from_ref(&ward));
    assert_eq!(
        cells(&filled_by(schema.node(&town).expect("the choice"), &ward).await?),
        [
            ("Paris", Some("N")),
            ("Lyon", Some("South")),
            ("Nice", None),
            ("Brest", None)
        ]
    );

    Ok(())
}
