use app::models::schema::{
    Audience, Cells, ChoiceOption, ChoiceOptions, Condition, Fill, FillColumn, FillingOption, NodeAttributes, NodeId,
    NodeKind, OptionId, SchemaError,
};
use app::models::{
    self, Answers, ApplicationAtom, ApplicationChangeset, ApplicationState, ChangesetKind, FieldKey, FilledFrom, Form,
    FormOptions, Import, ImportMode, ImportedOption, Merge, OnSubmission, OptionSet, Overlay, Repository, RowId,
    RowRef, Schema, Shown, TeamMembership, User, UserAgent,
};
use laravel::model::create;
use laravel::str;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support;

use support::{after, first, labelled};

/// What each town fills in the number of its inhabitants, the date it is one since and its motto
/// with, then which desk of the reviewers it goes to and who is there. The date of Lyon can't be
/// read, its motto is longer than the form takes, and Nice has nothing but a desk.
const TOWNS: [(&str, [&str; 5]); 3] = [
    ("Paris", ["2 133 111", "01/03/1850", "Afloat", "1", "Ann"]),
    (
        "Lyon",
        ["522 250", "n/a", "Forward, forward, Lyon the best", "2", "Bob"],
    ),
    ("Nice", ["", "", "", "2", ""]),
];

struct Fields {
    town: NodeId,
    inhabitants: NodeId,
    since: NodeId,
    /// 10 characters at most.
    motto: NodeId,
    /// For the reviewers only, who have to answer it.
    desk: NodeId,
    /// For the reviewers only, and shown for the second desk.
    contact: NodeId,
    stays: NodeId,
    /// A choice in each of the stays, which fills in the country.
    place: NodeId,
    country: NodeId,
    /// In each of the stays, for the reviewers only: the place fills it in too.
    visa: NodeId,
    /// A choice for the reviewers only, which fills in the officer.
    office: NodeId,
    officer: NodeId,
    /// Hides the motto once it is on.
    discreet: NodeId,
}

struct Fixture {
    application: models::Application,
    owner: User,
    fields: Fields,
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

fn for_reviewers(attributes: NodeAttributes) -> NodeAttributes {
    NodeAttributes {
        audience: Audience::Reviewers,
        ..attributes
    }
}

fn text(max_length: Option<u32>) -> NodeKind {
    NodeKind::Text {
        required: false,
        max_length,
    }
}

fn browser() -> UserAgent {
    UserAgent::new("Firefox")
}

/// What an option fills the fields in with, given the cells for them in order.
fn cells(fields: &[&NodeId], cells: &[&str]) -> Cells {
    let cells = fields.iter().zip(cells);

    cells
        .map(|(field, cell)| ((*field).clone(), (*cell).to_owned()))
        .collect()
}

/// Options that a choice lists itself, each with the cells for the fields in order.
fn listed(fields: &[&NodeId], options: &[(&str, &[&str])]) -> FormOptions {
    let options = options.iter().map(|(label, written)| FillingOption {
        option: ChoiceOption {
            label: (*label).to_owned(),
            ..ChoiceOption::default()
        },
        cells: cells(fields, written),
    });

    FormOptions {
        listed: Some(options.collect()),
        filled: fields.iter().map(|field| (*field).clone()).collect(),
        ..FormOptions::default()
    }
}

/// As `listed`, for options that an option set keeps.
async fn imported(
    repository: &Repository,
    fields: &[&NodeId],
    options: &[(&str, &[&str])],
) -> laravel::Result<FormOptions> {
    let options: Vec<ImportedOption> = options
        .iter()
        .map(|(label, written)| ImportedOption {
            label: (*label).to_owned(),
            value: None,
            cells: cells(fields, written),
        })
        .collect();
    let fills = (1..)
        .zip(fields)
        .map(|(column, field)| Fill {
            node: (*field).clone(),
            column: Some(FillColumn {
                index: column,
                header: None,
            }),
        })
        .collect();
    let set = OptionSet::import(repository, &options, fills).await?;

    Ok(FormOptions {
        import: Some(Import {
            set: set.id,
            mode: ImportMode::Replace,
        }),
        ..FormOptions::default()
    })
}

/// Adds a choice ahead of the fields its options fill in.
async fn add_choice(
    repository: &Repository,
    label: &str,
    audience: Audience,
    parent: &NodeId,
    options: FormOptions,
) -> laravel::Result<NodeId> {
    repository
        .edit_node(None, Some(options), |schema, _, options| {
            let options = options.expect("the form gives the options");
            let choice = NodeAttributes {
                audience,
                ..field(
                    label,
                    NodeKind::Choice {
                        required: false,
                        options,
                    },
                )
            };
            let mut position = first();
            position.parent = Some(parent.clone());
            schema.add_node(choice, position)?;

            Ok(Vec::new())
        })
        .await?;

    Ok(labelled(
        &repository.draft_revision().first_or_fail().await?.schema,
        label,
    ))
}

/// An application just started, to a repository whose choices fill in other fields.
async fn fixture() -> laravel::Result<Fixture> {
    let owner = User::factory().create().await?;
    let mut repository = Repository::factory().with_reviewers().with_page().create().await?;

    let (discreet, inhabitants, since, motto, desk, contact, stays, country, visa, officer) = repository
        .edit_schema(|schema| {
            let discreet = schema.add_node(field("Discreet", NodeKind::Boolean { required: false }), first())?;
            let number = NodeKind::Integer {
                required: false,
                positive: false,
                min: None,
                max: None,
                unit: None,
            };
            let inhabitants = schema.add_node(field("Inhabitants", number), after(&discreet))?;
            let date = NodeKind::Date {
                required: false,
                past: false,
                min: None,
                max: None,
            };
            let since = schema.add_node(field("Since", date), after(&inhabitants))?;
            let motto = schema.add_node(
                NodeAttributes {
                    condition: Condition::parse(&json!(["=", format!("node:{discreet}"), false])).ok(),
                    ..field("Motto", text(Some(10)))
                },
                after(&since),
            )?;
            let desk_number = NodeKind::Integer {
                required: true,
                positive: false,
                min: None,
                max: None,
                unit: None,
            };
            let desk = schema.add_node(for_reviewers(field("Desk", desk_number)), after(&motto))?;
            let contact = schema.add_node(
                NodeAttributes {
                    condition: Condition::parse(&json!(["=", format!("node:{desk}"), 2])).ok(),
                    ..for_reviewers(field("Contact", text(None)))
                },
                after(&desk),
            )?;
            let stays = schema.add_node(field("Stays", NodeKind::Repetition), after(&contact))?;
            let mut inside = first();
            inside.parent = Some(stays.clone());
            let country = schema.add_node(field("Country", text(None)), inside)?;
            let mut next = after(&country);
            next.parent = Some(stays.clone());
            let visa = schema.add_node(for_reviewers(field("Visa", text(None))), next)?;
            let officer = schema.add_node(for_reviewers(field("Officer", text(None))), after(&stays))?;

            Ok((
                discreet,
                inhabitants,
                since,
                motto,
                desk,
                contact,
                stays,
                country,
                visa,
                officer,
            ))
        })
        .await?;

    let page = support::page();
    let hamlets: Vec<String> = (1..=100).map(|number| format!("Hamlet {number}")).collect();
    let mut towns: Vec<(&str, &[&str])> = TOWNS.iter().map(|(town, cells)| (*town, cells.as_slice())).collect();
    towns.extend(hamlets.iter().map(|hamlet| (hamlet.as_str(), [].as_slice())));
    let filled = [&inhabitants, &since, &motto, &desk, &contact];
    // With the hamlets, the towns are too many for a choice to list them. The other choices list theirs.
    let towns = imported(&repository, &filled, &towns).await?;
    let town = add_choice(&repository, "Town", Audience::Everyone, &page, towns).await?;
    let places: [(&str, &[&str]); 2] = [("Rome", &["Italy", "None"]), ("Oslo", &["Norway", "Needed"])];
    let places = listed(&[&country, &visa], &places);
    let place = add_choice(&repository, "Place", Audience::Everyone, &stays, places).await?;
    let offices: [(&str, &[&str]); 1] = [("Head office", &["Grace"])];
    let offices = listed(&[&officer], &offices);
    let office = add_choice(&repository, "Office", Audience::Reviewers, &page, offices).await?;
    repository.publish(&User::factory().create().await?, &browser()).await?;

    Ok(Fixture {
        application: models::Application::start(&repository, &owner).await?,
        owner,
        fields: Fields {
            town,
            inhabitants,
            since,
            motto,
            desk,
            contact,
            stays,
            place,
            country,
            visa,
            office,
            officer,
            discreet,
        },
    })
}

impl Fixture {
    /// The id of the option of the choice.
    async fn option(&self, choice: &NodeId, label: &str) -> laravel::Result<OptionId> {
        let schema = self.application.schema().await?;
        let options: &ChoiceOptions = schema
            .node(choice)
            .and_then(|node| node.attributes.kind.options())
            .expect("a choice");
        let options = OptionSet::options_of(options).await?;

        Ok(options
            .into_iter()
            .find(|option| option.label == label)
            .expect("the option")
            .id)
    }

    /// Sends the answer as the owner, from main as it is at the sequence.
    async fn write(&self, app: &Application, key: &str, value: Value, sequence: i32) -> TestResponse {
        app.put(format!("/applications/{}/answers/{key}", self.application.id))
            .acting_as(&self.owner)
            .header("accept", "application/json")
            .json(json!({ "sequence": sequence, "value": value }))
            .await
    }

    async fn pick(&self, app: &Application, town: &str, sequence: i32) -> laravel::Result<Value> {
        let option = self.option(&self.fields.town, town).await?;
        let response = self
            .write(app, self.fields.town.as_str(), json!(option), sequence)
            .await;
        response.assert_ok();

        Ok(response.json()["filled"].clone())
    }

    async fn draft(&self) -> laravel::Result<Form> {
        let draft = ApplicationChangeset::draft_of(&self.application).await?;

        let schema = self.application.schema().await?;

        Ok(Overlay::of(&self.application, &draft, &schema).await?.form())
    }

    async fn main(&self) -> laravel::Result<Form> {
        let application = self.application.fresh().await?.expect("the application exists");

        Ok(Answers::main(&application).await?.on(&application.schema().await?))
    }

    /// The live atom main has of the field.
    async fn on_main(&self, field: &NodeId) -> laravel::Result<ApplicationAtom> {
        ApplicationAtom::query()
            .filter(ApplicationAtom::application_id.eq(self.application.id))
            .filter(ApplicationAtom::node_id.eq(field))
            .filter(ApplicationAtom::since.is_not_null() & ApplicationAtom::until.is_null())
            .sole()
            .await
    }

    /// The correction of the owner, opened when it isn't.
    async fn correction(&self) -> laravel::Result<ApplicationChangeset> {
        ApplicationChangeset::open(&self.application, ChangesetKind::OwnerCorrection, &self.owner).await
    }

    /// The atoms the owner's correction holds, by their fields.
    async fn corrected(&self) -> laravel::Result<Vec<NodeId>> {
        let correction = self.correction().await?;
        let atoms = ApplicationAtom::query()
            .filter(ApplicationAtom::changeset_id.eq(correction.id))
            .get()
            .await?;

        Ok(atoms.into_iter().map(|atom| atom.node_id).collect())
    }

    async fn merge(&self) -> laravel::Result<Merge> {
        ApplicationChangeset::merge(
            &self.application,
            ChangesetKind::OwnerCorrection,
            &self.owner,
            &browser(),
        )
        .await
    }

    /// A member of the team the application was submitted to.
    async fn reviewer(&self) -> laravel::Result<User> {
        let team = self.application.team().first_or_fail().await?;
        let reviewer = User::factory().create().await?;
        create!(TeamMembership {
            team: &team,
            user: &reviewer
        })
        .await?;

        Ok(reviewer)
    }

    /// Merges a review of the reviewer's that gives the field the answer.
    async fn reviewed(&self, reviewer: &User, field: &NodeId, value: Value) -> laravel::Result<()> {
        let kind = ChangesetKind::Review;
        let sequence = self.main().await?.sequence();
        let review = ApplicationChangeset::open(&self.application, kind, reviewer).await?;
        review
            .write_answer(reviewer, &key(field, None), Some(value), sequence)
            .await?;
        let merged = ApplicationChangeset::merge(&self.application, kind, reviewer, &browser()).await?;
        assert_eq!(merged, Merge::Merged);

        Ok(())
    }

    /// Merges a correction of the owner's that picks the town.
    async fn moved_to(&self, app: &Application, town: &str) -> laravel::Result<()> {
        let sequence = self.main().await?.sequence();
        self.correction().await?;
        self.pick(app, town, sequence).await?;
        assert_eq!(self.merge().await?, Merge::Merged);

        Ok(())
    }

    /// Merges a correction of the field by another owner.
    async fn corrected_by_another(&self, field: &NodeId, value: Value, sequence: i32) -> laravel::Result<()> {
        let another = User::factory().create().await?;
        create!(models::ApplicationOwnership {
            application: &self.application,
            user: &another
        })
        .await?;
        let kind = ChangesetKind::OwnerCorrection;
        let correction = ApplicationChangeset::open(&self.application, kind, &another).await?;
        correction
            .write_answer(&another, &key(field, None), Some(value), sequence)
            .await?;
        let merged = ApplicationChangeset::merge(&self.application, kind, &another, &browser()).await?;
        assert_eq!(merged, Merge::Merged);

        Ok(())
    }
}

fn key(field: &NodeId, row: Option<&RowId>) -> FieldKey {
    FieldKey {
        node: field.clone(),
        row: row.cloned().map(RowRef::Id),
    }
}

/// What the field is answered, as it is written, and what it was last filled in with.
fn answered(form: &Form, field: &NodeId) -> (Option<String>, Option<String>) {
    let written = |shown: &Shown| shown.written(None).unwrap_or_default();
    let filled = form.filled().find(|(filled, _, _)| *filled == field);

    (
        form.value(field, None).map(written),
        filled.map(|(_, _, shown)| written(shown)),
    )
}

fn both(answer: &str, filled: &str) -> (Option<String>, Option<String>) {
    (Some(answer.to_owned()), Some(filled.to_owned()))
}

#[laravel::test]
async fn picking_an_option_fills_in_the_fields_of_its_choice(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        town,
        inhabitants,
        since,
        motto,
        desk,
        ..
    } = &fixture.fields;

    // What it fills in for the reviewers isn't filled in yet, and the applicant isn't told of it.
    assert_eq!(
        fixture.pick(&app, "Paris", 0).await?,
        json!({
            inhabitants.as_str(): {
                "value": { "type": "integer", "value": 2_133_111 },
                "filled": { "type": "integer", "value": 2_133_111 },
                "in_conflict": false,
            },
            since.as_str(): {
                "value": { "type": "date", "value": "1850-03-01" },
                "filled": { "type": "date", "value": "1850-03-01" },
                "in_conflict": false,
            },
            motto.as_str(): {
                "value": { "type": "text", "value": "Afloat" },
                "filled": { "type": "text", "value": "Afloat" },
                "in_conflict": false,
            },
        })
    );
    assert_eq!(fixture.draft().await?.value(desk, None), None);

    let atom = ApplicationAtom::query()
        .filter(ApplicationAtom::node_id.eq(inhabitants))
        .sole()
        .await?;
    assert_eq!(atom.written_by_id, Some(fixture.owner.id));
    assert_eq!(
        atom.filled_from,
        Some(FilledFrom::Option {
            node: town.clone(),
            option: fixture.option(town, "Paris").await?
        })
    );

    // Typing over it leaves what it was filled in with, which its page is told.
    fixture
        .write(&app, inhabitants.as_str(), json!(12), 0)
        .await
        .assert_no_content();
    app.get(format!("/applications/{}", fixture.application.id))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals(&format!("form.answers.values.{inhabitants}.value"), 12)
        .equals(&format!("form.answers.filled.{inhabitants}.value"), 2_133_111);

    // So does clearing it.
    fixture
        .write(&app, inhabitants.as_str(), json!(null), 0)
        .await
        .assert_no_content();
    assert_eq!(
        answered(&fixture.draft().await?, inhabitants),
        (None, Some("2,133,111".to_owned()))
    );

    Ok(())
}

#[laravel::test]
async fn another_option_overwrites_what_was_customised_and_the_same_one_keeps_it(
    app: Application,
) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        town,
        inhabitants,
        since,
        motto,
        ..
    } = &fixture.fields;

    fixture.write(&app, inhabitants.as_str(), json!(12), 0).await;
    // What was typed stays when the option has nothing for the field.
    fixture.pick(&app, "Nice", 0).await?;
    assert_eq!(
        answered(&fixture.draft().await?, inhabitants),
        (Some("12".to_owned()), None)
    );

    fixture.pick(&app, "Paris", 0).await?;
    assert_eq!(
        answered(&fixture.draft().await?, inhabitants),
        both("2,133,111", "2,133,111")
    );

    // The same option again, once the choice was cleared.
    fixture.write(&app, inhabitants.as_str(), json!(34), 0).await;
    fixture.write(&app, town.as_str(), json!(null), 0).await.assert_ok();
    assert_eq!(answered(&fixture.draft().await?, inhabitants), both("34", "2,133,111"));
    fixture.pick(&app, "Paris", 0).await?;
    assert_eq!(answered(&fixture.draft().await?, inhabitants), both("34", "2,133,111"));

    // Another has the last word. What it can't fill in, which was for Paris, is cleared.
    fixture.pick(&app, "Lyon", 0).await?;
    let draft = fixture.draft().await?;
    assert_eq!(answered(&draft, inhabitants), both("522,250", "522,250"));
    assert_eq!(answered(&draft, since), (None, None));
    assert_eq!(answered(&draft, motto), (None, None));

    Ok(())
}

#[laravel::test]
async fn a_choice_in_a_row_fills_in_its_row(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        stays, place, country, ..
    } = &fixture.fields;
    let draft = ApplicationChangeset::draft_of(&fixture.application).await?;
    let lid = str::uuid();
    let row = draft.add_row(&fixture.owner, stays, lid, "a0".to_owned(), 0).await?;
    let other = draft
        .add_row(&fixture.owner, stays, str::uuid(), "a1".to_owned(), 0)
        .await?;
    let rome = fixture.option(place, "Rome").await?;

    let response = fixture.write(&app, &format!("{place}:{lid}"), json!(rome), 0).await;
    response
        .assert_ok()
        .assert_json_path(&format!("filled.{country}.value.value"), "Italy");

    let form = fixture.draft().await?;
    assert_eq!(form.value(country, Some(&row)), Some(&Shown::Text("Italy".to_owned())));
    assert_eq!(form.value(country, Some(&other)), None);

    Ok(())
}

/// Submits the application with Paris picked, and a motto of its own.
async fn submitted(app: &Application) -> laravel::Result<Fixture> {
    let mut fixture = fixture().await?;
    fixture.pick(app, "Paris", 0).await?;
    fixture
        .write(app, fixture.fields.motto.as_str(), json!("Onwards"), 0)
        .await
        .assert_no_content();
    let owner = fixture.owner.clone();
    fixture.application.submit(&owner, &browser()).await?;

    Ok(fixture)
}

#[laravel::test]
async fn what_filled_in_a_field_goes_with_it_through_a_correction(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let inhabitants = &fixture.fields.inhabitants;
    let filled = fixture.on_main(inhabitants).await?;

    // Typed over in a correction, the field is still known to be filled in by the option.
    fixture.correction().await?;
    fixture
        .write(&app, inhabitants.as_str(), json!(12), 1)
        .await
        .assert_no_content();
    app.get(format!("/applications/{}/correction", fixture.application.id))
        .acting_as(&fixture.owner)
        .await
        .assert_inertia()
        .equals(&format!("form.answers.filled.{inhabitants}.value"), 2_133_111)
        .equals(&format!("correction.main.filled.{inhabitants}.value"), 2_133_111);

    // What main says is no change, whatever filled it in.
    fixture
        .write(&app, inhabitants.as_str(), json!(2_133_111), 1)
        .await
        .assert_no_content();
    assert_eq!(fixture.corrected().await?, []);

    fixture.write(&app, inhabitants.as_str(), json!(12), 1).await;
    assert_eq!(fixture.merge().await?, Merge::Merged);

    let merged = fixture.on_main(inhabitants).await?;
    assert_eq!(merged.since, Some(2));
    assert_eq!((merged.filled, merged.filled_from), (filled.filled, filled.filled_from));
    assert_eq!(answered(&fixture.main().await?, inhabitants), both("12", "2,133,111"));

    // The option is told to be the same from main too.
    fixture.correction().await?;
    fixture.write(&app, fixture.fields.town.as_str(), json!(null), 2).await;
    fixture.pick(&app, "Paris", 2).await?;
    assert_eq!(fixture.corrected().await?, []);

    Ok(())
}

#[laravel::test]
async fn going_back_on_a_choice_goes_back_on_what_it_filled_in(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let Fields {
        town,
        inhabitants,
        since,
        motto,
        ..
    } = &fixture.fields;
    fixture.correction().await?;

    // Picking what main has again leaves nothing to merge but what was customised.
    fixture.pick(&app, "Lyon", 1).await?;
    assert_eq!(fixture.corrected().await?.len(), 4);
    fixture.pick(&app, "Paris", 1).await?;
    assert_eq!(fixture.corrected().await?, std::slice::from_ref(motto));

    fixture.pick(&app, "Lyon", 1).await?;
    fixture.write(&app, since.as_str(), json!("1900-01-01"), 1).await;
    let response = app
        .delete(format!("/applications/{}/answers/{town}", fixture.application.id))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .await;
    response.assert_ok();

    // What was typed since is kept, and the others are as main has them.
    let filled = response.json()["filled"].clone();
    assert_eq!(filled[inhabitants.as_str()], json!(null));
    assert_eq!(filled[motto.as_str()], json!(null));
    assert_eq!(filled[since.as_str()]["value"]["value"], json!("1900-01-01"));
    assert_eq!(fixture.corrected().await?, std::slice::from_ref(since));

    Ok(())
}

#[laravel::test]
async fn keeping_a_choice_leaves_the_conflicts_of_what_it_filled_in(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let Fields { town, inhabitants, .. } = &fixture.fields;
    fixture.correction().await?;
    fixture.pick(&app, "Lyon", 1).await?;
    fixture.corrected_by_another(inhabitants, json!(12), 1).await?;

    // Written again from the latest version, as to keep it.
    let filled = fixture.pick(&app, "Lyon", 2).await?;
    assert_eq!(filled[inhabitants.as_str()]["in_conflict"], json!(true));
    assert_eq!(fixture.merge().await?, Merge::InConflict);

    // Another option is picked over what main has by now.
    let nice = fixture.pick(&app, "Nice", 2).await?;
    assert_eq!(nice[inhabitants.as_str()]["in_conflict"], json!(false));
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(answered(&fixture.main().await?, inhabitants), (None, None));
    assert_eq!(
        fixture.on_main(town).await?.since,
        fixture.on_main(inhabitants).await?.since
    );

    Ok(())
}

#[laravel::test]
async fn a_field_that_was_hidden_is_filled_in_again(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let Fields {
        town, motto, discreet, ..
    } = &fixture.fields;

    fixture.correction().await?;
    fixture.write(&app, discreet.as_str(), json!(true), 1).await;
    fixture.write(&app, town.as_str(), json!(null), 1).await;
    assert_eq!(fixture.merge().await?, Merge::Merged);
    let cleared = fixture.on_main(motto).await?;
    assert_eq!((cleared.since, cleared.filled_from), (Some(2), None));

    fixture.correction().await?;
    fixture.write(&app, discreet.as_str(), json!(false), 2).await;
    fixture.pick(&app, "Paris", 2).await?;
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(answered(&fixture.main().await?, motto), both("Afloat", "Afloat"));

    Ok(())
}

#[laravel::test]
async fn a_choice_for_the_reviewers_fills_in_their_fields(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let Fields { office, officer, .. } = &fixture.fields;
    let reviewer = fixture.reviewer().await?;
    let kind = ChangesetKind::Review;
    let review = ApplicationChangeset::open(&fixture.application, kind, &reviewer).await?;
    let head_office = fixture.option(office, "Head office").await?;

    let filled = review
        .write_answer(&reviewer, &key(office, None), Some(json!(head_office)), 1)
        .await?;
    assert_eq!(filled.keys().collect::<Vec<_>>(), [officer]);
    ApplicationChangeset::merge(&fixture.application, kind, &reviewer, &browser()).await?;

    assert_eq!(answered(&fixture.main().await?, officer), both("Grace", "Grace"));

    Ok(())
}

#[laravel::test]
async fn a_submission_fills_in_the_fields_for_the_reviewers(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let draft = ApplicationChangeset::draft_of(&fixture.application).await?;
    let row = draft
        .add_row(&fixture.owner, &fixture.fields.stays, str::uuid(), "a0".to_owned(), 0)
        .await?;
    let rome = fixture.option(&fixture.fields.place, "Rome").await?;
    let place = key(&fixture.fields.place, Some(&row));
    draft.write_answer(&fixture.owner, &place, Some(json!(rome)), 0).await?;
    fixture.pick(&app, "Lyon", 0).await?;
    let owner = fixture.owner.clone();
    fixture.application.submit(&owner, &browser()).await?;

    let Fields {
        town,
        desk,
        contact,
        visa,
        ..
    } = &fixture.fields;
    let main = fixture.main().await?;
    assert_eq!(answered(&main, desk), both("2", "2"));
    // The desk that was just filled in is what shows it.
    assert_eq!(answered(&main, contact), both("Bob", "Bob"));
    assert_eq!(main.value(visa, Some(&row)), Some(&Shown::Text("None".to_owned())));

    let atom = fixture.on_main(desk).await?;
    assert_eq!((atom.changeset_id, atom.since), (draft.id, Some(1)));
    assert_eq!(atom.written_by_id, Some(owner.id));
    assert_eq!(
        atom.filled_from,
        Some(FilledFrom::Option {
            node: town.clone(),
            option: fixture.option(town, "Lyon").await?
        })
    );

    // Its owners aren't told.
    let page = app
        .get(format!("/applications/{}", fixture.application.id))
        .acting_as(&owner)
        .await;
    page.assert_inertia()
        .missing(&format!("form.answers.values.{desk}"))
        .missing(&format!("form.answers.filled.{desk}"));
    page.assert_dont_see("Bob");

    Ok(())
}

#[laravel::test]
async fn an_application_is_approved_at_once_when_a_choice_fills_in_what_its_reviewers_have_to(
    app: Application,
) -> laravel::Result<()> {
    for (town, state) in [
        (Some("Paris"), ApplicationState::Approved),
        (None, ApplicationState::UnderReview),
    ] {
        let mut fixture = fixture().await?;
        let repository = fixture.application.repository().first_or_fail().await?;
        repository.set_on_submission(OnSubmission::Approve).await?;
        if let Some(town) = town {
            fixture.pick(&app, town, 0).await?;
        }

        let owner = fixture.owner.clone();
        fixture.application.submit(&owner, &browser()).await?;
        assert_eq!(fixture.application.state, state);
    }

    Ok(())
}

#[laravel::test]
async fn a_correction_leaves_what_the_reviewers_customised(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let Fields {
        inhabitants,
        desk,
        contact,
        ..
    } = &fixture.fields;
    assert_eq!(answered(&fixture.main().await?, desk), both("1", "1"));
    // The first desk hides it.
    assert_eq!(answered(&fixture.main().await?, contact), (None, None));

    fixture.moved_to(&app, "Lyon").await?;
    let main = fixture.main().await?;
    assert_eq!(answered(&main, desk), both("2", "2"));
    assert_eq!(answered(&main, contact), both("Bob", "Bob"));

    // Picking no other town fills in nothing.
    let filled = fixture.on_main(desk).await?;
    fixture.correction().await?;
    fixture.write(&app, inhabitants.as_str(), json!(12), 2).await;
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(fixture.on_main(desk).await?.id, filled.id);

    // Whatever the town, what a reviewer wrote stays, which hides who was there.
    let reviewer = fixture.reviewer().await?;
    fixture.reviewed(&reviewer, desk, json!(3)).await?;
    fixture.moved_to(&app, "Paris").await?;
    let main = fixture.main().await?;
    assert_eq!(answered(&main, desk), both("3", "1"));
    assert_eq!(answered(&main, contact), (None, None));

    // So does what they cleared.
    fixture.reviewed(&reviewer, desk, json!(null)).await?;
    fixture.moved_to(&app, "Lyon").await?;
    assert_eq!(answered(&fixture.main().await?, desk), (None, Some("2".to_owned())));

    // As the option fills it in, it follows the town again.
    fixture.reviewed(&reviewer, desk, json!(2)).await?;
    fixture.moved_to(&app, "Paris").await?;
    assert_eq!(answered(&fixture.main().await?, desk), both("1", "1"));

    Ok(())
}

#[laravel::test]
async fn a_correction_clears_what_it_filled_in_for_another_town(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let Fields { contact, .. } = &fixture.fields;

    fixture.moved_to(&app, "Lyon").await?;
    // Nice goes to the same desk, and has nobody there.
    fixture.moved_to(&app, "Nice").await?;
    assert_eq!(answered(&fixture.main().await?, contact), (None, None));

    // The desk of Paris hides who was there.
    fixture.moved_to(&app, "Lyon").await?;
    fixture.moved_to(&app, "Paris").await?;
    let cleared = fixture.on_main(contact).await?;
    assert_eq!((cleared.since, cleared.filled_from), (Some(5), None));

    Ok(())
}

#[laravel::test]
async fn a_review_is_in_conflict_with_what_a_correction_fills_in(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let desk = &fixture.fields.desk;
    let reviewer = fixture.reviewer().await?;
    let kind = ChangesetKind::Review;
    let review = ApplicationChangeset::open(&fixture.application, kind, &reviewer).await?;
    review
        .write_answer(&reviewer, &key(desk, None), Some(json!(3)), 1)
        .await?;

    // Its owner isn't kept from sending their correction.
    fixture.moved_to(&app, "Lyon").await?;
    let merged = ApplicationChangeset::merge(&fixture.application, kind, &reviewer, &browser()).await?;
    assert_eq!(merged, Merge::InConflict);

    Ok(())
}

#[laravel::test]
async fn a_reviewer_is_told_what_their_correction_fills_in(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let Fields {
        town, desk, contact, ..
    } = &fixture.fields;
    let reviewer = fixture.reviewer().await?;
    let outcome = format!(
        "/repositories/{}/applications/{}/correction/outcome",
        fixture.application.repository().first_or_fail().await?.id,
        fixture.application.id
    );
    app.get(&outcome).acting_as(&reviewer).await.assert_not_found();

    let kind = ChangesetKind::ReviewerCorrection;
    let correction = ApplicationChangeset::open(&fixture.application, kind, &reviewer).await?;
    let lyon = fixture.option(town, "Lyon").await?;
    correction
        .write_answer(&reviewer, &key(town, None), Some(json!(lyon)), 1)
        .await?;

    app.get(&outcome)
        .acting_as(&reviewer)
        .await
        .assert_ok()
        .assert_json_path(&format!("before.values.{desk}.value"), 1)
        .assert_json_path(&format!("after.values.{desk}.value"), 2)
        .assert_json_path(&format!("after.values.{contact}.value"), "Bob");
    // It is worked out, and not written.
    assert_eq!(answered(&fixture.main().await?, desk), both("1", "1"));

    app.get(&outcome).acting_as(&fixture.owner).await.assert_not_found();

    Ok(())
}

impl Fixture {
    /// The start link of the repository with the answers.
    async fn link(&self, answers: &[(&NodeId, &str)]) -> laravel::Result<String> {
        let path = self.application.repository().first_or_fail().await?.path().await?.slug;
        let answers: Vec<String> = answers
            .iter()
            .map(|(field, given)| format!("answers[{field}]={}", given.replace(' ', "%20")))
            .collect();

        Ok(format!("/start/{path}?{}", answers.join("&")))
    }

    /// Starts another application from the link, to go on with.
    async fn started_from(mut self, app: &Application, link: &str) -> laravel::Result<Fixture> {
        app.post(link).acting_as(&self.owner).await.assert_redirect();
        self.application = models::Application::query()
            .filter(models::Application::id.ne(self.application.id))
            .sole()
            .await?;

        Ok(self)
    }

    /// What the reader is told of the answers the field had: what each was sent with and by whom,
    /// the answer, and what filled it in.
    async fn versions(&self, app: &Application, reader: &User, field: &NodeId) -> laravel::Result<Vec<Value>> {
        let application = match reader.id == self.owner.id {
            true => format!("/applications/{}", self.application.id),
            false => format!(
                "/repositories/{}/applications/{}",
                self.application.repository().first_or_fail().await?.id,
                self.application.id
            ),
        };
        let response = app
            .get(format!("{application}/answers/{field}/versions"))
            .acting_as(reader)
            .await;
        response.assert_ok();
        let told: Value = response.json();

        Ok(told["versions"]
            .as_array()
            .expect("the versions")
            .iter()
            .map(|version| {
                json!([
                    version["kind"],
                    version["user"],
                    version["answer"]["value"],
                    version["filled_from"]
                ])
            })
            .collect())
    }
}

#[laravel::test]
async fn a_start_link_fills_in_the_draft(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        town,
        inhabitants,
        motto,
        desk,
        country,
        discreet,
        ..
    } = &fixture.fields;
    let link = fixture
        .link(&[
            (inhabitants, "12 000"),
            (town, "Paris"),
            (discreet, "no"),
            // It is longer than the form takes, which leaves the one of the town.
            (motto, "Forward, forward"),
            // Neither is the applicant's to fill in from there: it is for the reviewers, or in a row.
            (desk, "3"),
            (country, "Italy"),
        ])
        .await?;
    // Nor does what the form knows nothing of keep it from starting.
    let link = format!("{link}&answers[zzzz]=1&page=3");

    app.get(&link)
        .acting_as(&fixture.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("is_filled_in", true);

    let fixture = fixture.started_from(&app, &link).await?;
    let Fields {
        town,
        inhabitants,
        since,
        motto,
        desk,
        discreet,
        ..
    } = &fixture.fields;
    let draft = fixture.draft().await?;

    assert_eq!(answered(&draft, town), both("Paris", "Paris"));
    assert_eq!(draft.value(discreet, None), Some(&Shown::Boolean(false)));
    // What the link answers comes over what the town fills in.
    assert_eq!(draft.value(inhabitants, None), Some(&Shown::Integer(12_000)));
    assert!(answered(&draft, since).0.is_some());
    assert_eq!(answered(&draft, motto), both("Afloat", "Afloat"));
    assert_eq!(answered(&draft, desk), (None, None));
    assert_eq!(draft.rows(&fixture.fields.stays).len(), 0);

    // Another town overwrites it, as it does any other source.
    fixture.pick(&app, "Lyon", 0).await?;
    let draft = fixture.draft().await?;
    assert_eq!(draft.value(inhabitants, None), Some(&Shown::Integer(522_250)));

    Ok(())
}

#[laravel::test]
async fn a_start_link_the_form_can_make_nothing_of_starts_an_empty_draft(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let Fields {
        town,
        inhabitants,
        desk,
        ..
    } = &fixture.fields;
    let link = fixture
        .link(&[(town, "Atlantis"), (inhabitants, "many"), (desk, "3")])
        .await?;

    for link in [
        link.clone(),
        format!("{link}&answers=2"),
        link.replace("answers[", "answers[]"),
    ] {
        app.get(&link)
            .acting_as(&fixture.owner)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("is_filled_in", false);
    }

    let fixture = fixture.started_from(&app, &link).await?;
    assert_eq!(fixture.draft().await?.filled().count(), 0);

    Ok(())
}

#[laravel::test]
async fn a_start_link_names_an_option_by_its_id_its_value_or_its_label(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?;
    let mut repository = fixture.application.repository().first_or_fail().await?;
    let option = |label: &str, value: Option<&str>| ChoiceOption {
        id: OptionId::default(),
        label: label.to_owned(),
        value: value.map(str::to_owned),
    };
    // The third is called what the second is worth: the value goes first.
    let items = vec![
        option("Sea", None),
        option("Air", Some("sky")),
        option("sky", None),
        option("Land", None),
    ];
    let themes = repository
        .edit_schema(|schema| {
            let options = ChoiceOptions::inline(items);
            schema.add_node(
                field(
                    "Themes",
                    NodeKind::ChoiceList {
                        required: false,
                        options,
                    },
                ),
                first(),
            )
        })
        .await?;
    repository.publish(&User::factory().create().await?, &browser()).await?;
    fixture.application = fixture.application.fresh().await?.expect("the application exists");
    let land = fixture.option(&themes, "Land").await?;

    let link = fixture.link(&[]).await?;
    let list = [land.as_str(), "sky", "Sea", "Fire"].map(|name| format!("answers[{themes}][]={name}"));
    let fixture = fixture.started_from(&app, &format!("{link}{}", list.join("&"))).await?;

    let draft = fixture.draft().await?;
    let Some(Shown::ChoiceList(picked)) = draft.value(&themes, None) else {
        panic!("the themes are answered");
    };
    let picked: Vec<&str> = picked.iter().map(|option| option.label.as_str()).collect();
    assert_eq!(picked, ["Sea", "Air", "Land"]);

    Ok(())
}

#[laravel::test]
async fn the_history_of_a_field_tells_what_filled_it_in(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    let link = fixture.link(&[(&fixture.fields.inhabitants, "12000")]).await?;
    let mut fixture = fixture.started_from(&app, &link).await?;
    let owner = fixture.owner.clone();
    fixture.application.submit(&owner, &browser()).await?;
    let reviewer = fixture.reviewer().await?;
    let Fields {
        inhabitants,
        desk,
        contact,
        ..
    } = &fixture.fields;
    let from_town = json!({ "by": "option", "choice": "Town" });

    fixture.moved_to(&app, "Lyon").await?;
    let sequence = fixture.main().await?.sequence();
    fixture.correction().await?;
    fixture.write(&app, inhabitants.as_str(), json!(12), sequence).await;
    assert_eq!(fixture.merge().await?, Merge::Merged);

    for reader in [&owner, &reviewer] {
        assert_eq!(
            fixture.versions(&app, reader, inhabitants).await?,
            [
                json!(["draft", owner.email, 12000, { "by": "query" }]),
                json!(["owner_correction", owner.email, 522250, from_town]),
                // It was typed over.
                json!(["owner_correction", owner.email, 12, null]),
            ]
        );
    }

    // The applicant never answers a field they can't see: what they answer elsewhere fills it in, or
    // hides it. Their town leaves what a reviewer wrote as it is, which is nothing to tell.
    fixture.reviewed(&reviewer, desk, json!(3)).await?;
    fixture.moved_to(&app, "Nice").await?;
    fixture.reviewed(&reviewer, desk, json!(2)).await?;
    fixture.moved_to(&app, "Paris").await?;
    assert_eq!(
        fixture.versions(&app, &reviewer, desk).await?,
        [
            json!([null, null, 2, from_town]),
            json!(["review", reviewer.email, 3, null]),
            // They wrote what the town would have.
            json!(["review", reviewer.email, 2, null]),
            json!([null, null, 1, from_town]),
        ]
    );
    assert_eq!(
        fixture.versions(&app, &reviewer, contact).await?[0],
        json!([null, null, "Bob", from_town])
    );

    Ok(())
}

#[laravel::test]
async fn a_field_filled_in_on_submission_has_a_history(app: Application) -> laravel::Result<()> {
    let fixture = submitted(&app).await?;
    let reviewer = fixture.reviewer().await?;
    let repository = fixture.application.repository().first_or_fail().await?;

    for (reader, path, changed) in [
        (
            &fixture.owner,
            format!("/applications/{}", fixture.application.id),
            json!([]),
        ),
        (
            &reviewer,
            format!(
                "/repositories/{}/applications/{}",
                repository.id, fixture.application.id
            ),
            json!([fixture.fields.desk]),
        ),
    ] {
        app.get(path)
            .acting_as(reader)
            .await
            .assert_inertia()
            .equals("changed", changed);
    }

    Ok(())
}

impl Fixture {
    /// Publishes the form with changes to it, which the application then answers.
    async fn republished(
        mut self,
        change: impl Fn(&mut Schema, &Fields) -> Result<(), SchemaError>,
    ) -> laravel::Result<Fixture> {
        let mut repository = self.application.repository().first_or_fail().await?;
        repository.edit_schema(|schema| change(schema, &self.fields)).await?;
        repository.publish(&User::factory().create().await?, &browser()).await?;
        self.application = self.application.fresh().await?.expect("the application exists");

        Ok(self)
    }

    /// Makes what the town and the places fill in read-only.
    async fn read_only(self) -> laravel::Result<Fixture> {
        self.republished(|schema, fields| {
            for field in [&fields.inhabitants, &fields.since, &fields.motto, &fields.country] {
                changed(schema, field, |attributes| {
                    attributes.read_only = true;
                    if let NodeKind::Text { max_length, .. } = &mut attributes.kind {
                        *max_length = None;
                    }
                })?;
            }

            Ok(())
        })
        .await
    }

    /// The answers main has to what the town fills in.
    async fn filled_on_main(&self) -> laravel::Result<[Option<String>; 3]> {
        let main = self.main().await?;
        let Fields {
            inhabitants,
            since,
            motto,
            ..
        } = &self.fields;

        Ok([inhabitants, since, motto].map(|field| answered(&main, field).0))
    }
}

fn changed(schema: &mut Schema, node: &NodeId, change: impl Fn(&mut NodeAttributes)) -> Result<(), SchemaError> {
    let mut attributes = schema.node(node).expect("the node").attributes.clone();
    change(&mut attributes);

    schema.update_node(node, attributes, None).map(|_| ())
}

fn told(answer: &str) -> Option<String> {
    Some(answer.to_owned())
}

#[laravel::test]
async fn a_read_only_field_is_what_the_picked_option_has_for_it(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?;
    fixture
        .write(&app, fixture.fields.motto.as_str(), json!("Typed"), 0)
        .await
        .assert_no_content();
    let mut fixture = fixture.read_only().await?;
    let owner = fixture.owner.clone();

    // What was typed before the field was read-only is no option's.
    assert_eq!(answered(&fixture.draft().await?, &fixture.fields.motto), (None, None));

    let filled = fixture.pick(&app, "Paris", 0).await?;
    let Fields {
        town,
        inhabitants,
        since,
        motto,
        ..
    } = &fixture.fields;
    assert_eq!(filled[inhabitants.as_str()]["value"]["value"], json!(2_133_111));
    assert_eq!(answered(&fixture.draft().await?, motto), both("Afloat", "Afloat"));

    fixture
        .write(&app, motto.as_str(), json!("Forged"), 0)
        .await
        .assert_status(410);
    assert_eq!(answered(&fixture.draft().await?, motto), both("Afloat", "Afloat"));

    // Another option takes the place of everything, even of what it has nothing for.
    let filled = fixture.pick(&app, "Lyon", 0).await?;
    assert_eq!(filled[since.as_str()], json!(null));
    let draft = fixture.draft().await?;
    assert_eq!(answered(&draft, since), (None, None));
    assert_eq!(draft.value(inhabitants, None), Some(&Shown::Integer(522_250)));

    // So does picking none.
    let cleared = fixture.write(&app, town.as_str(), json!(null), 0).await;
    cleared.assert_ok();
    assert_eq!(answered(&fixture.draft().await?, inhabitants), (None, None));

    fixture.pick(&app, "Paris", 0).await?;
    fixture.application.submit(&owner, &browser()).await?;
    let Fields { inhabitants, motto, .. } = &fixture.fields;
    assert_eq!(answered(&fixture.main().await?, motto), both("Afloat", "Afloat"));
    let merged = fixture.on_main(inhabitants).await?;
    assert_eq!(merged.since, Some(1));
    assert!(matches!(merged.filled_from, Some(FilledFrom::Option { .. })));
    // Nobody is told to have written it.
    assert_eq!(
        fixture.versions(&app, &owner, motto).await?,
        [json!([null, null, "Afloat", { "by": "option", "choice": "Town" }])]
    );

    Ok(())
}

#[laravel::test]
async fn a_read_only_field_follows_its_choice_through_a_correction(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?.read_only().await?;
    let owner = fixture.owner.clone();
    fixture.pick(&app, "Paris", 0).await?;
    fixture.application.submit(&owner, &browser()).await?;
    let town = &fixture.fields.town;
    let paris = fixture.filled_on_main().await?;

    fixture.correction().await?;
    fixture.pick(&app, "Lyon", 1).await?;
    // The buffer has nothing of what the town fills in.
    assert_eq!(fixture.corrected().await?, std::slice::from_ref(town));

    // Going back on the choice goes back on it all.
    app.delete(format!("/applications/{}/answers/{town}", fixture.application.id))
        .acting_as(&fixture.owner)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path(&format!("filled.{}", fixture.fields.motto), json!(null));
    assert_eq!(fixture.merge().await?, Merge::Unchanged);
    assert_eq!(fixture.filled_on_main().await?, paris);

    // Only the choice is in conflict, which settles what it fills in too.
    fixture.correction().await?;
    fixture.pick(&app, "Lyon", 1).await?;
    let nice = fixture.option(town, "Nice").await?;
    fixture.corrected_by_another(town, json!(nice), 1).await?;
    assert_eq!(fixture.filled_on_main().await?, [None, None, None]);
    assert_eq!(fixture.merge().await?, Merge::InConflict);
    fixture.pick(&app, "Lyon", 2).await?;
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(
        fixture.filled_on_main().await?,
        [told("522,250"), None, told("Forward, forward, Lyon the best")]
    );

    Ok(())
}

#[laravel::test]
async fn a_read_only_field_shown_again_is_filled_in_again(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture().await?.read_only().await?;
    let owner = fixture.owner.clone();
    fixture.pick(&app, "Paris", 0).await?;
    fixture.application.submit(&owner, &browser()).await?;
    let Fields { motto, discreet, .. } = &fixture.fields;

    fixture.correction().await?;
    fixture.write(&app, discreet.as_str(), json!(true), 1).await;
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(answered(&fixture.main().await?, motto), (None, None));

    // The town isn't picked again.
    fixture.correction().await?;
    fixture.write(&app, discreet.as_str(), json!(false), 2).await;
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(answered(&fixture.main().await?, motto), both("Afloat", "Afloat"));

    Ok(())
}

#[laravel::test]
async fn a_field_made_read_only_takes_its_answer_from_the_choice_at_the_next_merge(
    app: Application,
) -> laravel::Result<()> {
    // Submitted with a motto of its own.
    let fixture = submitted(&app).await?.read_only().await?;
    let motto = &fixture.fields.motto;
    assert_eq!(answered(&fixture.main().await?, motto).0, told("Onwards"));

    fixture.correction().await?;
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(answered(&fixture.main().await?, motto), both("Afloat", "Afloat"));

    fixture.correction().await?;
    assert_eq!(fixture.merge().await?, Merge::Unchanged);

    Ok(())
}

#[laravel::test]
async fn a_read_only_field_in_a_row_goes_by_the_choice_of_its_row(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture()
        .await?
        .read_only()
        .await?
        .republished(|schema, fields| {
            changed(schema, &fields.place, |place| {
                place.condition = Condition::parse(&json!(["=", format!("node:{}", fields.discreet), false])).ok();
            })
        })
        .await?;
    let owner = fixture.owner.clone();
    let Fields {
        stays,
        place,
        country,
        discreet,
        ..
    } = &fixture.fields;
    let draft = ApplicationChangeset::draft_of(&fixture.application).await?;
    let mut rows = Vec::new();

    for (position, option) in [("a0", Some("Rome")), ("a1", Some("Oslo")), ("a2", None)] {
        let lid = str::uuid();
        rows.push(draft.add_row(&owner, stays, lid, position.to_owned(), 0).await?);

        if let Some(option) = option {
            let option = fixture.option(place, option).await?;
            fixture
                .write(&app, &format!("{place}:{lid}"), json!(option), 0)
                .await
                .assert_ok();
        }
    }

    let countries = |form: &Form| -> Vec<Option<Shown>> {
        rows.iter().map(|row| form.value(country, Some(row)).cloned()).collect()
    };
    let country_of = |name: &str| Some(Shown::Text(name.to_owned()));
    assert_eq!(
        countries(&fixture.draft().await?),
        [country_of("Italy"), country_of("Norway"), None]
    );

    // A choice that is hidden fills in nothing, for as long as it is.
    fixture.write(&app, discreet.as_str(), json!(true), 0).await;
    assert_eq!(countries(&fixture.draft().await?), [None, None, None]);
    // Its page has what it would, for when it is shown again.
    let first = format!("{country}:{}", rows[0]);
    app.get(format!("/applications/{}", fixture.application.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("form.answers.values", move |values: Value| {
            values[first.as_str()]["value"] == "Italy"
        });
    fixture.write(&app, discreet.as_str(), json!(false), 0).await;

    let mut application = fixture.application.clone();
    application.submit(&owner, &browser()).await?;
    fixture.application = application;
    assert_eq!(
        countries(&fixture.main().await?),
        [country_of("Italy"), country_of("Norway"), None]
    );

    // So does the page of a correction, of what the application has already.
    fixture.correction().await?;
    fixture.write(&app, discreet.as_str(), json!(true), 1).await;
    let first = format!("{country}:{}", rows[0]);
    app.get(format!("/applications/{}/correction", fixture.application.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("form.answers.values", move |values: Value| {
            values[first.as_str()]["value"] == "Italy"
        });
    assert_eq!(fixture.merge().await?, Merge::Merged);
    assert_eq!(countries(&fixture.main().await?), [None, None, None]);

    Ok(())
}

#[laravel::test]
async fn what_a_read_only_field_shows_is_asked_for_on_submission(app: Application) -> laravel::Result<()> {
    let mut fixture = fixture()
        .await?
        .read_only()
        .await?
        .republished(|schema, fields| {
            let district = NodeAttributes {
                condition: Condition::parse(&json!([">", format!("node:{}", fields.inhabitants), 1_000_000])).ok(),
                ..field(
                    "District",
                    NodeKind::Text {
                        required: true,
                        max_length: None,
                    },
                )
            };

            schema.add_node(district, after(&fields.inhabitants)).map(|_| ())
        })
        .await?;
    let owner = fixture.owner.clone();

    fixture.pick(&app, "Paris", 0).await?;
    assert!(fixture.application.submit(&owner, &browser()).await.is_err());

    fixture.pick(&app, "Lyon", 0).await?;
    fixture.application.submit(&owner, &browser()).await?;

    Ok(())
}

#[laravel::test]
async fn a_start_link_does_not_fill_in_a_read_only_field(app: Application) -> laravel::Result<()> {
    let fixture = fixture().await?.read_only().await?;
    let Fields { town, motto, .. } = &fixture.fields;

    let forged = fixture.link(&[(motto, "Forged")]).await?;
    app.get(&forged)
        .acting_as(&fixture.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("is_filled_in", false);

    let link = fixture.link(&[(motto, "Forged"), (town, "Paris")]).await?;
    let fixture = fixture.started_from(&app, &link).await?;
    assert_eq!(
        answered(&fixture.draft().await?, &fixture.fields.motto),
        both("Afloat", "Afloat")
    );

    Ok(())
}

/// What each region fills in the town, the climate and the branch of the reviewers with. The town
/// and the branch are choices that fill in fields of their own. The first region names the climate
/// by a value, and the last a town the form doesn't have.
const REGIONS: [(&str, &[&str]); 3] = [
    ("Paris region", &["Paris", "sea", "North"]),
    ("Rhône", &["Lyon", "Dry", "South"]),
    ("Elsewhere", &["", "Fog", "South"]),
];

/// The fixture, with a choice ahead of the others that fills in choices.
struct Chained {
    fixture: Fixture,
    region: NodeId,
    climate: NodeId,
    /// A choice for the reviewers only, which fills in the keeper.
    branch: NodeId,
    keeper: NodeId,
}

async fn chained() -> laravel::Result<Chained> {
    let mut fixture = fixture().await?;
    let mut repository = fixture.application.repository().first_or_fail().await?;
    let page = support::page();
    let keeper = repository
        .edit_schema(|schema| schema.add_node(for_reviewers(field("Keeper", text(None))), first()))
        .await?;
    let branches: [(&str, &[&str]); 2] = [("North", &["Nora"]), ("South", &["Sam"])];
    let branches = listed(&[&keeper], &branches);
    let branch = add_choice(&repository, "Branch", Audience::Reviewers, &page, branches).await?;
    // One is worth what another is called.
    let climates =
        [("Mild", Some("sea")), ("sea", None), ("Dry", None), ("Fog", None)].map(|(label, value)| ChoiceOption {
            id: OptionId::default(),
            label: label.to_owned(),
            value: value.map(str::to_owned),
        });
    let climates = FormOptions {
        listed: Some(climates.map(FillingOption::from).to_vec()),
        ..FormOptions::default()
    };
    let climate = add_choice(&repository, "Climate", Audience::Everyone, &page, climates).await?;
    let regions = listed(&[&fixture.fields.town, &climate, &branch], &REGIONS);
    let region = add_choice(&repository, "Region", Audience::Everyone, &page, regions).await?;
    // The last region names an option that the climate has, which then goes by another label.
    repository
        .edit_schema(|schema| {
            let mut attributes = schema.node(&climate).expect("the climate").attributes.clone();
            let items = match &mut attributes.kind {
                NodeKind::Choice {
                    options: ChoiceOptions::Inline { items, .. },
                    ..
                } => items,
                _ => unreachable!("the climate lists its options"),
            };
            items[3].option.label = "Mist".to_owned();

            schema.update_node(&climate, attributes, None)
        })
        .await?;
    repository.publish(&User::factory().create().await?, &browser()).await?;
    fixture.application = fixture.application.fresh().await?.expect("the application exists");

    Ok(Chained {
        fixture,
        region,
        climate,
        branch,
        keeper,
    })
}

impl Chained {
    /// Picks the region as the owner, and tells what the page is told was filled in.
    async fn pick(&self, app: &Application, region: &str, sequence: i32) -> laravel::Result<Value> {
        let option = self.fixture.option(&self.region, region).await?;
        let response = self
            .fixture
            .write(app, self.region.as_str(), json!(option), sequence)
            .await;
        response.assert_ok();

        Ok(response.json()["filled"].clone())
    }
}

#[laravel::test]
async fn a_choice_that_is_filled_in_fills_in_its_own_fields(app: Application) -> laravel::Result<()> {
    let chained = chained().await?;
    let Chained {
        fixture,
        region,
        climate,
        branch,
        keeper,
    } = &chained;
    let Fields {
        town,
        inhabitants,
        since,
        motto,
        ..
    } = &fixture.fields;

    // The page is told of them all, but for what is the reviewers'.
    let filled = chained.pick(&app, "Paris region", 0).await?;
    let told: Vec<&str> = filled
        .as_object()
        .expect("the fields")
        .keys()
        .map(String::as_str)
        .collect();
    let mut expected = [town, climate, inhabitants, since, motto].map(NodeId::as_str);
    expected.sort_unstable();
    assert_eq!(told, expected);
    assert_eq!(filled[town.as_str()]["value"]["value"]["label"], json!("Paris"));
    assert_eq!(filled[inhabitants.as_str()]["value"]["value"], json!(2_133_111));

    let draft = fixture.draft().await?;
    assert_eq!(answered(&draft, town), both("Paris", "Paris"));
    // An option is named by its value ahead of its label.
    assert_eq!(answered(&draft, climate), both("Mild", "Mild"));
    assert_eq!(answered(&draft, motto), both("Afloat", "Afloat"));
    assert_eq!((draft.value(branch, None), draft.value(keeper, None)), (None, None));

    // Each is filled in from the choice that has it among its fields.
    let from = async |field: &NodeId| {
        let atom = ApplicationAtom::query()
            .filter(ApplicationAtom::node_id.eq(field))
            .sole()
            .await?;

        Ok::<_, laravel::Error>(atom.filled_from)
    };
    assert_eq!(
        from(town).await?,
        Some(FilledFrom::Option {
            node: region.clone(),
            option: fixture.option(region, "Paris region").await?
        })
    );
    assert_eq!(
        from(inhabitants).await?,
        Some(FilledFrom::Option {
            node: town.clone(),
            option: fixture.option(town, "Paris").await?
        })
    );

    chained.pick(&app, "Rhône", 0).await?;
    let draft = fixture.draft().await?;
    assert_eq!(answered(&draft, town), both("Lyon", "Lyon"));
    assert_eq!(answered(&draft, inhabitants), both("522,250", "522,250"));

    // A cell that names no option leaves the choice without one, and what it filled in as it is.
    chained.pick(&app, "Elsewhere", 0).await?;
    let draft = fixture.draft().await?;
    assert_eq!((draft.value(town, None), draft.value(climate, None)), (None, None));
    assert_eq!(answered(&draft, inhabitants), both("522,250", "522,250"));

    Ok(())
}

#[laravel::test]
async fn a_choice_that_keeps_its_option_fills_in_nothing(app: Application) -> laravel::Result<()> {
    let chained = chained().await?;
    let fixture = &chained.fixture;
    let Fields { town, inhabitants, .. } = &fixture.fields;
    chained.pick(&app, "Paris region", 0).await?;

    // Nice has no inhabitants to tell of.
    fixture.pick(&app, "Nice", 0).await?;
    fixture
        .write(&app, chained.region.as_str(), json!(null), 0)
        .await
        .assert_ok();
    chained.pick(&app, "Paris region", 0).await?;

    // The same region keeps the town that was picked over its own, which fills in nothing again.
    let draft = fixture.draft().await?;
    assert_eq!(answered(&draft, town), both("Nice", "Paris"));
    assert_eq!(draft.value(inhabitants, None), None);

    // Another has the last word, down to what its town fills in.
    chained.pick(&app, "Rhône", 0).await?;
    let draft = fixture.draft().await?;
    assert_eq!(answered(&draft, town), both("Lyon", "Lyon"));
    assert_eq!(answered(&draft, inhabitants), both("522,250", "522,250"));

    Ok(())
}

#[laravel::test]
async fn going_back_on_a_choice_goes_back_on_what_the_choices_it_filled_in_did(
    app: Application,
) -> laravel::Result<()> {
    let mut chained = chained().await?;
    chained.pick(&app, "Paris region", 0).await?;
    let owner = chained.fixture.owner.clone();
    chained.fixture.application.submit(&owner, &browser()).await?;
    let fixture = &chained.fixture;
    let Fields {
        town,
        inhabitants,
        since,
        ..
    } = &fixture.fields;

    fixture.correction().await?;
    chained.pick(&app, "Rhône", 1).await?;
    assert!(fixture.corrected().await?.contains(inhabitants));
    fixture.write(&app, since.as_str(), json!("1900-01-01"), 1).await;

    let response = app
        .delete(format!(
            "/applications/{}/answers/{}",
            fixture.application.id, chained.region
        ))
        .acting_as(&owner)
        .header("accept", "application/json")
        .await;
    response.assert_ok();

    // What was typed since is kept, and the others are as main has them.
    let filled = response.json()["filled"].clone();
    assert_eq!(filled[town.as_str()], json!(null));
    assert_eq!(filled[inhabitants.as_str()], json!(null));
    assert_eq!(filled[since.as_str()]["value"]["value"], json!("1900-01-01"));
    assert_eq!(fixture.corrected().await?, std::slice::from_ref(since));

    Ok(())
}

#[laravel::test]
async fn a_choice_for_the_reviewers_that_a_merge_fills_in_fills_in_its_own_fields(
    app: Application,
) -> laravel::Result<()> {
    let mut chained = chained().await?;
    chained.pick(&app, "Paris region", 0).await?;
    let owner = chained.fixture.owner.clone();
    chained.fixture.application.submit(&owner, &browser()).await?;
    let Chained {
        fixture,
        branch,
        keeper,
        ..
    } = &chained;

    let main = fixture.main().await?;
    assert_eq!(answered(&main, branch), both("North", "North"));
    assert_eq!(answered(&main, keeper), both("Nora", "Nora"));
    // The town was filled in when the region was picked, and fills in the desk like any other.
    assert_eq!(answered(&main, &fixture.fields.desk), both("1", "1"));
    assert_eq!(
        fixture.on_main(keeper).await?.filled_from,
        Some(FilledFrom::Option {
            node: branch.clone(),
            option: fixture.option(branch, "North").await?
        })
    );

    // Its owners aren't told.
    let page = app
        .get(format!("/applications/{}", fixture.application.id))
        .acting_as(&owner)
        .await;
    page.assert_inertia()
        .missing(&format!("form.answers.values.{branch}"))
        .missing(&format!("form.answers.values.{keeper}"));
    page.assert_dont_see("Nora");

    // A correction leaves what the reviewers made of a field, and tells what it would be.
    let reviewer = fixture.reviewer().await?;
    fixture.reviewed(&reviewer, keeper, json!("Hopper")).await?;
    let sequence = fixture.main().await?.sequence();
    fixture.correction().await?;
    chained.pick(&app, "Rhône", sequence).await?;
    assert_eq!(fixture.merge().await?, Merge::Merged);

    let main = fixture.main().await?;
    assert_eq!(answered(&main, branch), both("South", "South"));
    assert_eq!(answered(&main, keeper), both("Hopper", "Sam"));

    // A choice they picked another option of is left too, and fills in nothing again.
    let north = fixture.option(branch, "North").await?;
    fixture.reviewed(&reviewer, branch, json!(north)).await?;
    assert_eq!(answered(&fixture.main().await?, keeper), both("Nora", "Nora"));
    let sequence = fixture.main().await?.sequence();
    fixture.correction().await?;
    chained.pick(&app, "Elsewhere", sequence).await?;
    assert_eq!(fixture.merge().await?, Merge::Merged);

    let main = fixture.main().await?;
    assert_eq!(answered(&main, branch), both("North", "South"));
    assert_eq!(answered(&main, keeper), both("Nora", "Nora"));

    Ok(())
}

#[laravel::test]
async fn a_start_link_fills_in_what_the_choices_it_fills_in_do(app: Application) -> laravel::Result<()> {
    let chained = chained().await?;
    let (town, inhabitants) = (
        chained.fixture.fields.town.clone(),
        chained.fixture.fields.inhabitants.clone(),
    );
    let link = chained.fixture.link(&[(&chained.region, "Rhône")]).await?;
    let fixture = chained.fixture.started_from(&app, &link).await?;

    let draft = fixture.draft().await?;
    assert_eq!(answered(&draft, &town), both("Lyon", "Lyon"));
    assert_eq!(answered(&draft, &inhabitants), both("522,250", "522,250"));

    Ok(())
}
