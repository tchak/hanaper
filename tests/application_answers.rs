use app::http::Notice;
use app::models::schema::{
    Audience, Children, ChoiceOption, ChoiceOptions, NodeAttributes, NodeId, NodeKind, OptionId, Position, Unit,
};
use app::models::{
    self, Answer, ApplicationAtom, ApplicationChangeset, AtomData, AtomKind, ChangesetKind, FieldKey, Form, Overlay,
    Repository, RowId, RowMarker, Schema, Shown, User, UserAgent,
};
use laravel::model::{create, row};
use laravel::str::{self, Uuid};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::support;

use support::write_answer;

/// The fields of the form an applicant fills in.
struct Fields {
    name: NodeId,
    age: NodeId,
    height: NodeId,
    born: NodeId,
    arrived: NodeId,
    consents: NodeId,
    colour: NodeId,
    colours: NodeId,
    red: OptionId,
    /// The options of the list, which are its own.
    reds: OptionId,
    blues: OptionId,
    note: NodeId,
    section: NodeId,
    children: NodeId,
    child: NodeId,
}

/// An application started by its owner, to a repository whose form has a field of each type, one
/// for the reviewers, and a repetition.
struct Fixture {
    application: models::Application,
    owner: User,
    schema: Schema,
    fields: Fields,
}

async fn fixture() -> laravel::Result<Fixture> {
    let owner = User::factory().create().await?;
    let mut repository = Repository::factory().with_reviewers().with_form().create().await?;

    let fields = repository
        .edit_schema(|schema| {
            let page = schema.nodes()[0].id.clone();
            let mut last: Option<NodeId> = None;
            let mut add = |schema: &mut Schema, attributes: NodeAttributes| {
                let at = Position {
                    parent: Some(page.clone()),
                    after: last.clone(),
                };
                let id = schema.add_node(attributes, at)?;
                last = Some(id.clone());

                Ok::<_, app::models::schema::SchemaError>(id)
            };

            let name = add(
                schema,
                field(
                    "Name",
                    NodeKind::Text {
                        required: true,
                        max_length: Some(10),
                    },
                ),
            )?;
            let age = add(schema, field("Age", integer(None)))?;
            let height = add(
                schema,
                field(
                    "Height",
                    NodeKind::Float {
                        required: false,
                        positive: false,
                        min: None,
                        max: None,
                        unit: Some(Unit::Metre),
                    },
                ),
            )?;
            let born = add(
                schema,
                field(
                    "Born",
                    NodeKind::Date {
                        required: false,
                        past: false,
                        min: None,
                        max: None,
                    },
                ),
            )?;
            let arrived = add(
                schema,
                field(
                    "Arrived",
                    NodeKind::DateTime {
                        required: false,
                        past: false,
                        min: None,
                        max: None,
                    },
                ),
            )?;
            let consents = add(schema, field("Consents", NodeKind::Boolean { required: false }))?;
            let colour = add(
                schema,
                field(
                    "Colour",
                    NodeKind::Choice {
                        required: false,
                        options: options(),
                    },
                ),
            )?;
            let colours = add(
                schema,
                field(
                    "Colours",
                    NodeKind::ChoiceList {
                        required: false,
                        options: options(),
                    },
                ),
            )?;
            let note = add(
                schema,
                NodeAttributes {
                    audience: Audience::Reviewers,
                    ..text("Note")
                },
            )?;
            let section = add(schema, field("Section", NodeKind::Section))?;
            schema.add_node(
                text("Inside"),
                Position {
                    parent: Some(section.clone()),
                    after: None,
                },
            )?;
            let children = add(schema, field("Children", NodeKind::Repetition))?;
            let child = schema.add_node(
                text("Child"),
                Position {
                    parent: Some(children.clone()),
                    after: None,
                },
            )?;

            let ids = |id: &NodeId| -> Vec<OptionId> {
                let node = schema.node(id).expect("the choice exists");
                let items = node.attributes.kind.inline_options().expect("inline options");

                items.iter().map(|item| item.option.id.clone()).collect()
            };
            let [red, _] = <[OptionId; 2]>::try_from(ids(&colour)).expect("two options");
            let [reds, blues] = <[OptionId; 2]>::try_from(ids(&colours)).expect("two options");

            Ok(Fields {
                name,
                age,
                height,
                born,
                arrived,
                consents,
                colour,
                colours,
                red,
                reds,
                blues,
                note,
                section,
                children,
                child,
            })
        })
        .await?;

    let manager = User::factory().create().await?;
    repository.publish(&manager, &UserAgent::new("Firefox")).await?;

    let application = models::Application::start(&repository, &owner).await?;
    let schema = repository
        .published_revision()
        .first()
        .await?
        .expect("the repository is published")
        .schema;

    Ok(Fixture {
        application,
        owner,
        schema,
        fields,
    })
}

fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn text(label: &str) -> NodeAttributes {
    field(
        label,
        NodeKind::Text {
            required: false,
            max_length: None,
        },
    )
}

fn integer(unit: Option<Unit>) -> NodeKind {
    NodeKind::Integer {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit,
    }
}

fn options() -> ChoiceOptions {
    let option = |label: &str| ChoiceOption {
        id: OptionId::default(),
        label: label.to_owned(),
        value: None,
    };

    ChoiceOptions::inline([option("Red"), option("Blue")])
}

/// Answers what the form requires, which is text, then submits it to the repository's team.
async fn submit(fixture: &mut Fixture) -> laravel::Result<()> {
    for place in fixture.schema.placed() {
        if place.node.attributes.kind.is_required() {
            write_answer(&fixture.application, &fixture.owner, &place.node.id, json!("Ada")).await?;
        }
    }

    fixture
        .application
        .submit(&fixture.owner, &UserAgent::new("Firefox"))
        .await
}

fn answer(application: &models::Application, key: &str) -> String {
    format!("/applications/{}/answers/{key}", application.id)
}

fn rows(application: &models::Application) -> String {
    format!("/applications/{}/rows", application.id)
}

/// Sends the answer to the field as the owner, from a view of the draft.
async fn write(app: &Application, fixture: &Fixture, key: &str, value: Value) -> TestResponse {
    app.put(answer(&fixture.application, key))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .json(json!({ "sequence": 0, "value": value }))
        .await
}

async fn add_row(app: &Application, fixture: &Fixture, lid: Uuid, position: &str) -> TestResponse {
    app.post(rows(&fixture.application))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .json(json!({
            "repetition": fixture.fields.children,
            "lid": lid,
            "position": position,
            "sequence": 0,
        }))
        .await
}

async fn change_row(app: &Application, fixture: &Fixture, row: &str, change: Value) -> TestResponse {
    let mut change = change;
    change["sequence"] = json!(0);

    app.put(format!("{}/{row}", rows(&fixture.application)))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .json(change)
        .await
}

async fn draft(fixture: &Fixture) -> laravel::Result<ApplicationChangeset> {
    ApplicationChangeset::draft_of(&fixture.application).await
}

/// The draft as its owners are shown it.
async fn view(fixture: &Fixture) -> laravel::Result<Form> {
    let draft = draft(fixture).await?;

    Ok(Overlay::of(&fixture.application, &draft, &fixture.schema).await?.form())
}

fn row_id(response: &TestResponse) -> RowId {
    let body: Value = response.json();
    let id = body["id"].as_str().expect("the row's id").to_owned();

    RowId::from(id)
}

#[laravel::test]
async fn an_application_is_started_with_a_draft_its_owners_share(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let draft = draft(&fixture).await?;

    assert_eq!(draft.kind, ChangesetKind::Draft);
    assert_eq!(draft.author_id, None);
    assert!(draft.is_open());

    // None of them opens another, of their own.
    let opened = ApplicationChangeset::open(&fixture.application, ChangesetKind::Draft, &fixture.owner).await;
    assert!(opened.is_err());
    assert_eq!(ApplicationChangeset::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn owners_save_their_answers_a_field_at_a_time(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        name,
        age,
        height,
        born,
        arrived,
        consents,
        colour,
        colours,
        red,
        reds,
        blues,
        ..
    } = &fixture.fields;

    for (field, value) in [
        (name, json!("Ada")),
        (age, json!(36)),
        (height, json!(1.65)),
        (born, json!("1815-12-10")),
        (arrived, json!("1835-07-08T14:30")),
        (consents, json!(true)),
        (colour, json!(red)),
        (colours, json!([blues, reds])),
    ] {
        write(&app, &fixture, field.as_str(), value).await.assert_no_content();
    }

    let form = view(&fixture).await?;
    assert_eq!(form.value(name, None), Some(&Shown::Text("Ada".to_owned())));
    assert_eq!(form.value(age, None), Some(&Shown::Integer(36)));
    assert_eq!(form.value(height, None), Some(&Shown::Float(1.65)));
    assert_eq!(form.value(born, None), Some(&Shown::Date(date(1815, 12, 10))));
    assert_eq!(
        form.value(arrived, None),
        Some(&Shown::DateTime(date(1835, 7, 8).at(14, 30, 0, 0)))
    );
    assert_eq!(form.value(consents, None), Some(&Shown::Boolean(true)));
    // An option keeps its label, and a list goes in the order of the options.
    let option = |id: &OptionId, label: &str| ChoiceOption {
        id: id.clone(),
        label: label.to_owned(),
        value: None,
    };
    assert_eq!(form.value(colour, None), Some(&Shown::Choice(option(red, "Red"))));
    assert_eq!(
        form.value(colours, None),
        Some(&Shown::ChoiceList(vec![option(reds, "Red"), option(blues, "Blue")]))
    );

    // Saved again, a field holds the last value, written by its owner from a view of the draft.
    write(&app, &fixture, name.as_str(), json!("Ada King"))
        .await
        .assert_no_content();

    let atom = ApplicationAtom::query()
        .filter(ApplicationAtom::node_id.eq(name))
        .sole()
        .await?;
    assert_eq!(atom.changeset_id, draft(&fixture).await?.id);
    assert_eq!(atom.written_by_id, Some(fixture.owner.id));
    assert_eq!(atom.base, 0);
    assert_eq!(atom.replaces_id, None);
    assert_eq!(atom.since, None);
    assert_eq!(
        view(&fixture).await?.value(name, None),
        Some(&Shown::Text("Ada King".to_owned()))
    );

    // A field cleared in the draft leaves nothing of it behind, there being nothing on main to clear.
    write(&app, &fixture, name.as_str(), json!(null))
        .await
        .assert_no_content();
    write(&app, &fixture, colours.as_str(), json!([]))
        .await
        .assert_no_content();

    assert!(
        !ApplicationAtom::query()
            .filter(ApplicationAtom::node_id.is_in([name.clone(), colours.clone()]))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn what_isnt_an_answer_of_its_field_is_refused(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        name,
        age,
        height,
        born,
        arrived,
        consents,
        colour,
        colours,
        red,
        reds,
        ..
    } = &fixture.fields;

    for (field, value) in [
        (name, json!("Ada Lovelace, Countess")),
        (name, json!("Ada\nL")),
        (name, json!(12)),
        (age, json!("36")),
        (age, json!(36.5)),
        (height, json!(1.6555)),
        (born, json!("1815-13-10")),
        (born, json!("10/12/1815")),
        (arrived, json!("1835-07-08T14:30:15")),
        (consents, json!("yes")),
        (colour, json!("nothing")),
        (colour, json!([red])),
        (colours, json!([reds, reds])),
        (colours, json!(reds)),
        // The options of a choice are its own.
        (colours, json!([red])),
    ] {
        write(&app, &fixture, field.as_str(), value)
            .await
            .assert_invalid(&["value"]);
    }

    assert!(!ApplicationAtom::query().exists().await?);

    Ok(())
}

#[laravel::test]
async fn only_the_fields_for_everyone_are_written_to_a_draft(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        name,
        note,
        section,
        child,
        ..
    } = &fixture.fields;

    // A key that names no field at all isn't one the form had.
    for key in ["not-a-key", section.as_str()] {
        write(&app, &fixture, key, json!("Ada")).await.assert_not_found();
    }
    for key in [
        "nothing".to_owned(),
        note.to_string(),
        // A field in a repetition is written in a row, and one outside in none.
        child.to_string(),
        format!("{name}:{}", str::uuid()),
        format!("{child}:{}", str::uuid()),
        format!("{child}:rbbb"),
    ] {
        write(&app, &fixture, &key, json!("Ada")).await.assert_status(410);
    }

    // A view can't be ahead of main.
    app.put(answer(&fixture.application, name.as_str()))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .json(json!({ "sequence": 1, "value": "Ada" }))
        .await
        .assert_invalid(&["sequence"]);

    assert!(!ApplicationAtom::query().exists().await?);

    Ok(())
}

#[laravel::test]
async fn only_the_owners_of_a_draft_write_to_it(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let stranger = User::factory().create().await?;
    let name = fixture.fields.name.clone();

    app.put(answer(&fixture.application, name.as_str()))
        .acting_as(&stranger)
        .header("accept", "application/json")
        .json(json!({ "sequence": 0, "value": "Ada" }))
        .await
        .assert_not_found();

    submit(&mut fixture).await?;

    // The page that sends it is told why, once loaded again.
    let refused = write(&app, &fixture, name.as_str(), json!("Ada")).await;
    refused.assert_status(409);
    app.get(format!("/applications/{}", fixture.application.id))
        .acting_as(&fixture.owner)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::SubmittedMeanwhile);
    add_row(&app, &fixture, str::uuid(), "a0").await.assert_status(409);

    Ok(())
}

#[laravel::test]
async fn rows_are_added_once_and_named_by_their_lid_until_their_id_is_known(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields { children, child, .. } = &fixture.fields;
    let (ada, byron) = (str::uuid(), str::uuid());

    // The ids of rows are those of the application, handed out once.
    let response = add_row(&app, &fixture, ada, "a1").await;
    response.assert_ok();
    let first = row_id(&response);
    assert_eq!(Some(&first), RowId::nth(0).as_ref());

    let retried = add_row(&app, &fixture, ada, "a1").await;
    assert_eq!(row_id(&retried), first);

    let second = row_id(&add_row(&app, &fixture, byron, "a0").await);
    assert_eq!(Some(&second), RowId::nth(1).as_ref());
    assert_eq!(fixture.application.fresh().await?.expect("the application").next_id, 2);

    // A row's fields are written by its lid as well as by its id.
    write(&app, &fixture, &format!("{child}:{ada}"), json!("Ada"))
        .await
        .assert_no_content();
    write(&app, &fixture, &format!("{child}:{second}"), json!("Byron"))
        .await
        .assert_no_content();

    let form = view(&fixture).await?;
    assert_eq!(form.rows(children), [second.clone(), first.clone()]);
    assert_eq!(form.value(child, Some(&first)), Some(&Shown::Text("Ada".to_owned())));
    assert_eq!(form.value(child, Some(&second)), Some(&Shown::Text("Byron".to_owned())));

    // Moved and deleted, by its lid or its id, a row keeps its lid until the draft is merged.
    change_row(&app, &fixture, &ada.to_string(), json!({ "position": "a0V" }))
        .await
        .assert_json_path("id", json!(first));
    assert_eq!(view(&fixture).await?.rows(children), [second.clone(), first.clone()]);
    change_row(&app, &fixture, first.as_str(), json!({ "position": "Zz" }))
        .await
        .assert_ok();
    assert_eq!(view(&fixture).await?.rows(children), [first.clone(), second.clone()]);

    change_row(&app, &fixture, second.as_str(), json!({ "deleted": true }))
        .await
        .assert_ok();
    let form = view(&fixture).await?;
    assert_eq!(form.rows(children), std::slice::from_ref(&first));
    assert_eq!(form.value(child, Some(&second)), None);

    change_row(&app, &fixture, byron.to_string().as_str(), json!({ "deleted": false }))
        .await
        .assert_ok();
    assert_eq!(view(&fixture).await?.rows(children), [first.clone(), second.clone()]);
    let marker = ApplicationAtom::query()
        .filter(ApplicationAtom::row_id.eq(&first) & ApplicationAtom::node_id.eq(children))
        .sole()
        .await?;
    assert_eq!(marker.lid, Some(ada));

    Ok(())
}

#[laravel::test]
async fn a_row_is_taken_back_again_once_it_is_gone(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let child = &fixture.fields.child;
    let lid = str::uuid();
    let take_back = async |path: String| {
        app.delete(path)
            .acting_as(&fixture.owner)
            .header("accept", "application/json")
            .await
    };

    add_row(&app, &fixture, lid, "a1").await.assert_ok();
    write(&app, &fixture, &format!("{child}:{lid}"), json!("Ada"))
        .await
        .assert_no_content();

    // A request whose answer was lost is sent again: it has nothing left to take back.
    for _ in 0..2 {
        take_back(format!("{}/{lid}", rows(&fixture.application)))
            .await
            .assert_no_content();
        assert!(!ApplicationAtom::query().exists().await?);
    }
    take_back(answer(&fixture.application, &format!("{child}:{lid}")))
        .await
        .assert_no_content();

    Ok(())
}

#[laravel::test]
async fn taking_back_the_answer_to_a_repetition_leaves_its_row_alone(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields { children, child, .. } = &fixture.fields;
    let lid = str::uuid();

    let row = row_id(&add_row(&app, &fixture, lid, "a1").await);
    write(&app, &fixture, &format!("{child}:{lid}"), json!("Ada"))
        .await
        .assert_no_content();

    // The key of a repetition in a row is that of the row's marker, which is no answer.
    app.delete(answer(&fixture.application, &format!("{children}:{lid}")))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .await
        .assert_no_content();

    let form = view(&fixture).await?;
    assert_eq!(form.rows(children), std::slice::from_ref(&row));
    assert_eq!(form.value(child, Some(&row)), Some(&Shown::Text("Ada".to_owned())));

    Ok(())
}

#[laravel::test]
async fn a_repetition_holds_so_many_rows(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let children = &fixture.fields.children;
    let draft = draft(&fixture).await?;

    // Those it has, but one.
    for nth in 0..NodeKind::MAX_ROWS as u64 - 1 {
        create!(ApplicationAtom {
            application_id: fixture.application.id,
            changeset_id: draft.id,
            node_id: children.clone(),
            row_id: RowId::nth(1_000 + nth).expect("a row's id"),
            kind: AtomKind::Row,
            data: AtomData::Row(RowMarker {
                position: "a0".to_owned(),
                deleted: false,
            }),
        })
        .await?;
    }

    let last = str::uuid();
    let response = add_row(&app, &fixture, last, "a1").await;
    response.assert_ok();
    let id = row_id(&response);
    add_row(&app, &fixture, str::uuid(), "a2")
        .await
        .assert_invalid(&["repetition"]);
    // Sent again, the last row added is only told again.
    add_row(&app, &fixture, last, "a1")
        .await
        .assert_json_path("id", json!(id));

    // A row deleted makes room, which it can't be restored to once another takes it.
    change_row(&app, &fixture, id.as_str(), json!({ "deleted": true }))
        .await
        .assert_ok();
    add_row(&app, &fixture, str::uuid(), "a2").await.assert_ok();
    change_row(&app, &fixture, id.as_str(), json!({ "deleted": false }))
        .await
        .assert_invalid(&["deleted"]);
    // Moved, it still is.
    change_row(&app, &fixture, id.as_str(), json!({ "position": "a3" }))
        .await
        .assert_ok();

    assert_eq!(view(&fixture).await?.rows(children).len(), NodeKind::MAX_ROWS);

    Ok(())
}

#[laravel::test]
async fn a_draft_adds_so_many_rows_deleted_ones_included(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let children = &fixture.fields.children;
    let draft = draft(&fixture).await?;
    let added: Vec<_> = (0..NodeKind::MAX_ADDED_ROWS - 1)
        .map(|nth| {
            row!(ApplicationAtom {
                application_id: fixture.application.id,
                changeset_id: draft.id,
                node_id: children.clone(),
                row_id: RowId::nth(10_000 + nth).expect("a row's id"),
                kind: AtomKind::Row,
                data: AtomData::Row(RowMarker {
                    position: "a0".to_owned(),
                    deleted: true,
                }),
                lid: str::uuid(),
            })
        })
        .collect();
    ApplicationAtom::insert(added).await?;

    let last = str::uuid();
    add_row(&app, &fixture, last, "a1").await.assert_ok();
    add_row(&app, &fixture, str::uuid(), "a2")
        .await
        .assert_invalid(&["repetition"]);
    // The last one is only told again.
    add_row(&app, &fixture, last, "a1").await.assert_ok();

    assert_eq!(view(&fixture).await?.rows(children).len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_row_is_added_where_the_client_puts_it_and_to_a_repetition(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;

    // The client can place a row only against a key it writes itself.
    for position in ["a-1", "", "1", "a", "b1", "a00", "Zz0", "A00000000000000000000000000"] {
        add_row(&app, &fixture, str::uuid(), position)
            .await
            .assert_invalid(&["position"]);
    }

    app.post(rows(&fixture.application))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .json(json!({
            "repetition": fixture.fields.name,
            "lid": str::uuid(),
            "position": "a0",
            "sequence": 0,
        }))
        .await
        .assert_status(410);
    change_row(&app, &fixture, "rbbb", json!({ "deleted": true }))
        .await
        .assert_status(410);

    assert!(!ApplicationAtom::query().exists().await?);
    assert_eq!(fixture.application.fresh().await?.expect("the application").next_id, 0);

    Ok(())
}

#[laravel::test]
async fn a_row_is_written_to_through_its_own_repetition_only(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields { children, child, .. } = &fixture.fields;
    let mut repository = fixture.application.repository().first_or_fail().await?;
    let pets = repository
        .edit_schema(|schema| {
            let page = schema.nodes()[0].id.clone();
            let pets = schema.add_node(
                field("Pets", NodeKind::Repetition),
                Position {
                    parent: Some(page),
                    after: Some(children.clone()),
                },
            )?;
            schema.add_node(
                text("Pet"),
                Position {
                    parent: Some(pets.clone()),
                    after: None,
                },
            )?;

            Ok(pets)
        })
        .await?;
    repository
        .publish(&User::factory().create().await?, &UserAgent::new("Firefox"))
        .await?;

    let response = app
        .post(rows(&fixture.application))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .json(json!({
            "repetition": pets,
            "lid": str::uuid(),
            "position": "a0",
            "sequence": 0,
        }))
        .await;
    response.assert_ok();
    let pet = row_id(&response);

    write(&app, &fixture, &format!("{child}:{pet}"), json!("Rex"))
        .await
        .assert_status(410);

    assert!(
        !ApplicationAtom::query()
            .filter(ApplicationAtom::node_id.eq(child))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn a_row_whose_repetition_left_the_form_is_written_to_no_more(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields { children, child, .. } = &fixture.fields;
    let row = row_id(&add_row(&app, &fixture, str::uuid(), "a0").await);
    let mut repository = fixture.application.repository().first_or_fail().await?;
    repository
        .edit_schema(|schema| schema.remove_node(children, Children::Remove).map(|_| ()))
        .await?;
    repository
        .publish(&User::factory().create().await?, &UserAgent::new("Firefox"))
        .await?;

    // A page opened before the form changed still sends what it has of the row. It is told why that
    // is refused, once loaded again.
    let refused = change_row(&app, &fixture, row.as_str(), json!({ "deleted": true })).await;
    refused.assert_status(410);
    app.get(format!("/applications/{}", fixture.application.id))
        .acting_as(&fixture.owner)
        .with_cookies_from(&refused)
        .await
        .assert_inertia()
        .flash("notice", Notice::FormChangedMeanwhile);
    write(&app, &fixture, &format!("{child}:{row}"), json!("Ada"))
        .await
        .assert_status(410);

    let marker = ApplicationAtom::query()
        .filter(ApplicationAtom::row_id.eq(&row) & ApplicationAtom::node_id.eq(children))
        .sole()
        .await?;
    assert_eq!(
        marker.data,
        AtomData::Row(RowMarker {
            position: "a0".to_owned(),
            deleted: false,
        })
    );

    Ok(())
}

#[laravel::test]
async fn a_change_reverted_leaves_the_buffer(_app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let name = &fixture.fields.name;

    // Main has the answer already, as once the draft is merged.
    let merged = create!(ApplicationChangeset {
        application: &fixture.application,
        author: &fixture.owner,
        kind: ChangesetKind::OwnerCorrection,
        sequence: 1,
        repository_revision_id: fixture.application.repository_revision_id,
        merged_at: laravel::now(),
        user_agent: "Tests",
    })
    .await?;
    let on_main = create!(ApplicationAtom {
        application_id: fixture.application.id,
        changeset_id: merged.id,
        node_id: name.clone(),
        kind: AtomKind::Value,
        data: AtomData::Value(Answer::Text {
            value: Some("Ada".to_owned()),
        }),
        since: 1,
    })
    .await?;
    let correction = create!(ApplicationChangeset {
        application: &fixture.application,
        author: &fixture.owner,
        kind: ChangesetKind::OwnerCorrection,
    })
    .await?;
    let in_buffer = || {
        ApplicationAtom::query()
            .filter(ApplicationAtom::changeset_id.eq(correction.id))
            .first()
    };

    let key: FieldKey = name.as_str().parse().expect("a field's key");

    correction
        .write_answer(&fixture.owner, &key, Some(json!("Ada King")), 1)
        .await?;
    let written = in_buffer().await?.expect("the change is in the buffer");
    assert_eq!(written.replaces_id, Some(on_main.id));
    assert_eq!(written.base, 1);

    correction
        .write_answer(&fixture.owner, &key, Some(json!("Ada")), 1)
        .await?;
    assert!(in_buffer().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_switch_turned_off_again_leaves_the_buffer(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let consents = &fixture.fields.consents;
    let in_draft = || {
        ApplicationAtom::query()
            .filter(ApplicationAtom::node_id.eq(consents))
            .exists()
    };

    // A switch is off until it is turned on, so turning it off says what main says.
    write(&app, &fixture, consents.as_str(), json!(true))
        .await
        .assert_no_content();
    assert!(in_draft().await?);

    write(&app, &fixture, consents.as_str(), json!(false))
        .await
        .assert_no_content();
    assert!(!in_draft().await?);

    // And so does clearing it.
    write(&app, &fixture, consents.as_str(), json!(true))
        .await
        .assert_no_content();
    write(&app, &fixture, consents.as_str(), json!(null))
        .await
        .assert_no_content();
    assert!(!in_draft().await?);

    Ok(())
}

#[laravel::test]
async fn only_the_reviewers_are_shown_the_fields_for_them_and_their_answers(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let Fields {
        name,
        consents,
        note,
        children,
        child,
        ..
    } = &fixture.fields;
    let byron = str::uuid();

    write(&app, &fixture, name.as_str(), json!("Ada"))
        .await
        .assert_no_content();
    let row = row_id(&add_row(&app, &fixture, byron, "a0").await);
    write(&app, &fixture, &format!("{child}:{byron}"), json!("Byron"))
        .await
        .assert_no_content();

    // What the reviewers wrote on main, which the owners aren't shown.
    let review = create!(ApplicationChangeset {
        application: &fixture.application,
        author: &fixture.owner,
        kind: ChangesetKind::Review,
        sequence: 1,
        repository_revision_id: fixture.application.repository_revision_id,
        merged_at: laravel::now(),
        user_agent: "Tests",
    })
    .await?;
    create!(ApplicationAtom {
        application_id: fixture.application.id,
        changeset_id: review.id,
        node_id: note.clone(),
        kind: AtomKind::Value,
        data: AtomData::Value(Answer::Text {
            value: Some("Seen".to_owned()),
        }),
        since: 1,
    })
    .await?;

    let page = format!("/applications/{}", fixture.application.id);
    let never_names_the_note = |value: Value| !value.to_string().contains(note.as_str());

    app.get(&page)
        .acting_as(&fixture.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Applications/Show")
        .equals("can.write", true)
        .equals("form.few_options", 7)
        .satisfies("form.nodes", never_names_the_note)
        .equals("form.answers.sequence", 1)
        .equals(
            &format!("form.answers.values.{name}"),
            json!({ "type": "text", "value": "Ada" }),
        )
        // A switch that was never switched on is off.
        .equals(&format!("form.answers.values.{consents}.value"), false)
        .equals(&format!("form.answers.values.{child}:{row}.value"), "Byron")
        .equals(
            &format!("form.answers.rows.{children}"),
            json!([{ "id": row, "position": "a0" }]),
        )
        .satisfies("form.answers.values", never_names_the_note);

    let (name, note) = (name.clone(), note.clone());
    submit(&mut fixture).await?;

    // Submitted, main is read, which the draft was merged into.
    app.get(&page)
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals("can.write", false)
        .equals(&format!("form.answers.values.{name}.value"), "Ada")
        .satisfies("form", |form: Value| !form.to_string().contains(note.as_str()));

    let team = fixture.application.team().first_or_fail().await?;
    let reviewer = team.memberships().first_or_fail().await?.user().first_or_fail().await?;
    let repository = fixture.application.repository().first_or_fail().await?;

    app.get(format!(
        "/repositories/{}/applications/{}",
        repository.id, fixture.application.id
    ))
    .acting_as(&reviewer)
    .await
    .assert_ok()
    .assert_inertia()
    .satisfies("form.nodes", |nodes: Value| nodes.to_string().contains(note.as_str()))
    .equals(&format!("form.answers.values.{name}.value"), "Ada")
    .equals(&format!("form.answers.values.{note}.value"), "Seen");

    Ok(())
}

#[laravel::test]
async fn a_page_tells_the_answers_read_before_its_last_write_from_those_read_since(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let name = fixture.fields.name.as_str();
    let page = format!("/applications/{}", fixture.application.id);
    let read_at = async || {
        let response = app.get(&page).acting_as(&fixture.owner).await;
        let read_at = response
            .assert_inertia()
            .prop("form.answers.read_at")
            .and_then(Value::as_i64);

        read_at.expect("when the answers were read")
    };

    let before = read_at().await;
    app.travel(1.second());
    let written = write(&app, &fixture, name, json!("Ada")).await;
    let saved_at: i64 = written
        .header("x-saved-at")
        .expect("when the answer was saved")
        .parse()
        .expect("a time in milliseconds");
    app.travel(1.second());

    assert!(before < saved_at);
    assert!(saved_at < read_at().await);

    // What is refused is saved at no time.
    let refused = write(&app, &fixture, "nothing", json!("Ada")).await;
    assert_eq!(refused.header("x-saved-at"), None);

    Ok(())
}

#[laravel::test]
async fn a_page_asks_whether_its_user_is_signed_in_without_leaving_for_the_page_to_sign_in(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let page = format!("/applications/{}", fixture.application.id);

    app.get(&page)
        .header("accept", "application/json")
        .await
        .assert_status(401);
    app.get(&page)
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .await
        .assert_ok();

    Ok(())
}
