use app::models::Schema;
use app::models::schema::{
    Audience, Bound, Change, Children, ChoiceOption, ChoiceOptions, Condition, ConditionSource, DescribedCondition,
    NodeAttributes, NodeId, NodeKind, OptionChanges, OptionId, Position, PropertyChange, SchemaDiff, SchemaError,
    SchemaIssue, Unit, Values,
};
use laravel::str::Uuid;
use laravel::time::civil::{self, date};
use serde_json::json;

use crate::support;

use support::{after, blank, first};

/// The moment a schema is looked at for what keeps it from being published.
fn now() -> civil::DateTime {
    date(2026, 5, 10).at(14, 30, 0, 0)
}

fn labelled(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn section(label: &str) -> NodeAttributes {
    labelled(label, NodeKind::Section)
}

fn text(label: &str) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Text {
            required: false,
            max_length: None,
        },
    )
}

fn choice(label: &str, items: Vec<ChoiceOption>) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Choice {
            required: false,
            options: ChoiceOptions::inline(items),
        },
    )
}

fn option(label: &str) -> ChoiceOption {
    ChoiceOption {
        id: OptionId::default(),
        label: label.to_owned(),
        value: None,
    }
}

fn first_in(parent: &NodeId) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: None,
    }
}

fn number(number: f64) -> Option<Bound> {
    Some(Bound::Number(number))
}

fn values<T>(before: T, after: T) -> Values<T> {
    Values { before, after }
}

/// The schema `Identity[Name Age] Notes`, and the ids of its nodes in that order.
fn form() -> Result<(Schema, [NodeId; 4]), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    let age = schema.add_node(
        text("Age"),
        Position {
            parent: Some(identity.clone()),
            after: Some(name.clone()),
        },
    )?;
    let notes = schema.add_node(text("Notes"), after(&identity))?;

    Ok((schema, [identity, name, age, notes]))
}

/// The changes in order, each as where the node is and what became of it: `Identity/Name changed`.
fn outline(diff: &SchemaDiff) -> Vec<String> {
    diff.changes()
        .iter()
        .map(|change| {
            // Past the page, which holds them all.
            let mut place: Vec<String> = change.path.iter().skip(1).cloned().collect();
            place.push(change.attributes.label.clone());

            let what = match &change.change {
                Change::Added => "added",
                Change::Removed => "removed",
                Change::Changed {
                    moved: true,
                    properties,
                } if properties.is_empty() => "moved",
                Change::Changed { moved: true, .. } => "moved and changed",
                Change::Changed { moved: false, .. } => "changed",
            };

            format!("{} {what}", place.join("/"))
        })
        .collect()
}

fn properties_of(diff: &SchemaDiff, id: &NodeId) -> Vec<PropertyChange> {
    let change = diff.changes().iter().find(|change| change.id == *id);

    match change.map(|change| &change.change) {
        Some(Change::Changed { properties, .. }) => properties.clone(),
        other => panic!("expected the node to have changed, got {other:?}"),
    }
}

#[test]
fn a_schema_that_asks_for_the_same_form_has_no_changes() -> Result<(), SchemaError> {
    let (published, [_, name, ..]) = form()?;
    let mut draft = published.clone();

    assert!(published.diff(&draft).is_empty());

    // What was changed and changed back isn't a change, however many times it took.
    draft.update_node(&name, text("Full name"), None)?;
    draft.update_node(&name, text("Name"), None)?;
    let other = draft.add_node(text("Other"), first())?;
    draft.remove_node(&other, Children::Restrict)?;

    assert_ne!(published, draft);
    assert!(published.diff(&draft).is_empty());

    Ok(())
}

#[test]
fn a_field_set_only_changes_with_its_properties() -> Result<(), SchemaError> {
    let mut published = blank();
    let address = published.add_node(labelled("Address", NodeKind::FieldSet), first())?;
    published.add_node(text("City"), first_in(&address))?;
    let mut draft = published.clone();

    assert!(published.diff(&draft).is_empty());

    draft.update_node(&address, labelled("Home", NodeKind::FieldSet), None)?;
    assert_eq!(
        properties_of(&published.diff(&draft), &address),
        [PropertyChange::Label(values("Address".to_owned(), "Home".to_owned()))]
    );

    Ok(())
}

#[test]
fn the_nodes_one_schema_has_and_the_other_doesnt_are_added_or_removed() -> Result<(), SchemaError> {
    let (schema, [identity, ..]) = form()?;
    let empty = blank();

    assert_eq!(
        outline(&empty.diff(&schema)),
        [
            "Identity added",
            "Identity/Name added",
            "Identity/Age added",
            "Notes added"
        ]
    );
    assert_eq!(
        outline(&schema.diff(&empty)),
        [
            "Identity removed",
            "Identity/Name removed",
            "Identity/Age removed",
            "Notes removed"
        ]
    );

    // The changes follow the new schema, then come the nodes that are gone.
    let mut draft = schema.clone();
    draft.remove_node(&identity, Children::Remove)?;
    draft.add_node(text("Email"), first())?;

    assert_eq!(
        outline(&schema.diff(&draft)),
        [
            "Email added",
            "Identity removed",
            "Identity/Name removed",
            "Identity/Age removed"
        ]
    );

    Ok(())
}

#[test]
fn a_node_is_followed_by_its_id_through_the_changes_to_its_properties() -> Result<(), SchemaError> {
    let (published, [identity, name, age, _]) = form()?;
    let mut draft = published.clone();

    let full_name = NodeAttributes {
        description: Some("As on your passport.".to_owned()),
        ..labelled(
            "Full name",
            NodeKind::Text {
                required: true,
                max_length: Some(80),
            },
        )
    };
    draft.update_node(&name, full_name, None)?;
    draft.update_node(
        &identity,
        NodeAttributes {
            audience: Audience::Reviewers,
            ..section("Identity")
        },
        None,
    )?;

    let diff = published.diff(&draft);
    let for_reviewers = PropertyChange::Audience(values(Audience::Everyone, Audience::Reviewers));

    // What a node for the reviewers holds became theirs with it.
    assert_eq!(
        outline(&diff),
        ["Identity changed", "Identity/Full name changed", "Identity/Age changed"]
    );
    assert_eq!(properties_of(&diff, &identity), std::slice::from_ref(&for_reviewers));
    assert_eq!(properties_of(&diff, &age), std::slice::from_ref(&for_reviewers));
    assert_eq!(
        properties_of(&diff, &name),
        [
            PropertyChange::Label(values("Name".to_owned(), "Full name".to_owned())),
            PropertyChange::Description(values(None, Some("As on your passport.".to_owned()))),
            for_reviewers,
            PropertyChange::Required(values(false, true)),
            PropertyChange::MaxLength(values(None, Some(80))),
        ]
    );

    Ok(())
}

#[test]
fn the_bounds_of_a_number_change_whatever_its_type() -> Result<(), SchemaError> {
    let integer = |min, max| {
        labelled(
            "Children",
            NodeKind::Integer {
                required: false,
                positive: false,
                min,
                max,
                unit: None,
            },
        )
    };
    let float = |min, max| {
        labelled(
            "Income",
            NodeKind::Float {
                required: false,
                positive: false,
                min,
                max,
                unit: None,
            },
        )
    };

    let mut published = blank();
    let children = published.add_node(integer(Some(0), None), first())?;
    let income = published.add_node(float(None, Some(99.5)), first())?;

    let mut draft = published.clone();
    draft.update_node(&children, integer(Some(1), Some(12)), None)?;
    draft.update_node(&income, float(None, None), None)?;

    let diff = published.diff(&draft);

    assert_eq!(
        properties_of(&diff, &children),
        [
            PropertyChange::Min(values(number(0.0), number(1.0))),
            PropertyChange::Max(values(None, number(12.0))),
        ]
    );
    assert_eq!(
        properties_of(&diff, &income),
        [PropertyChange::Max(values(number(99.5), None))]
    );

    Ok(())
}

#[test]
fn a_number_that_has_to_be_positive_has_it_told_whatever_its_type() -> Result<(), SchemaError> {
    let integer = NodeKind::Integer {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit: None,
    };
    let float = NodeKind::Float {
        required: false,
        positive: true,
        min: None,
        max: None,
        unit: None,
    };

    let mut published = blank();
    let income = published.add_node(labelled("Income", integer.clone()), first())?;

    let mut draft = published.clone();
    draft.update_node(&income, labelled("Income", float.clone()), None)?;

    assert_eq!(
        properties_of(&published.diff(&draft), &income),
        [
            PropertyChange::Type(values(integer, float)),
            PropertyChange::Positive(values(false, true)),
        ]
    );

    Ok(())
}

#[test]
fn a_number_given_another_unit_has_it_told_ahead_of_its_bounds() -> Result<(), SchemaError> {
    let height = |min, unit| {
        labelled(
            "Height",
            NodeKind::Integer {
                required: false,
                positive: false,
                min,
                max: None,
                unit,
            },
        )
    };

    let mut published = blank();
    let converted = published.add_node(height(Some(100), Some(Unit::Centimetre)), first())?;
    let counted = published.add_node(height(Some(100), None), first())?;

    let mut draft = published.clone();
    draft.update_node(&converted, height(Some(1), Some(Unit::Metre)), Some(&published))?;
    draft.update_node(&counted, height(Some(100), Some(Unit::Centimetre)), Some(&published))?;

    let diff = published.diff(&draft);

    assert_eq!(
        properties_of(&diff, &converted),
        [
            PropertyChange::Unit(values(Some(Unit::Centimetre), Some(Unit::Metre))),
            PropertyChange::Min(values(number(100.0), number(1.0))),
        ]
    );
    assert_eq!(
        properties_of(&diff, &counted),
        [PropertyChange::Unit(values(None, Some(Unit::Centimetre)))]
    );

    Ok(())
}

#[test]
fn a_text_given_several_lines_keeps_its_length_compared() -> Result<(), SchemaError> {
    let mut published = blank();
    let short = NodeKind::Text {
        required: false,
        max_length: Some(200),
    };
    let long = NodeKind::TextLong {
        required: false,
        max_length: Some(2000),
    };
    let story = published.add_node(labelled("Story", short.clone()), first())?;

    let mut draft = published.clone();
    draft.update_node(&story, labelled("Story", long.clone()), None)?;

    assert_eq!(
        properties_of(&published.diff(&draft), &story),
        [
            PropertyChange::Type(values(short, long)),
            PropertyChange::MaxLength(values(Some(200), Some(2000))),
        ]
    );

    Ok(())
}

#[test]
fn a_number_given_the_other_type_of_number_keeps_its_bounds_compared() -> Result<(), SchemaError> {
    let mut published = blank();
    let integer = NodeKind::Integer {
        required: false,
        positive: false,
        min: Some(0),
        max: Some(10),
        unit: None,
    };
    let float = NodeKind::Float {
        required: true,
        positive: false,
        min: Some(0.0),
        max: Some(10.5),
        unit: None,
    };
    let age = published.add_node(labelled("Age", integer.clone()), first())?;
    let name = published.add_node(text("Name"), first())?;

    let mut draft = published.clone();
    draft.update_node(&age, labelled("Age", float.clone()), None)?;
    draft.update_node(&name, labelled("Name", integer), None)?;

    let diff = published.diff(&draft);

    assert_eq!(
        properties_of(&diff, &age),
        [
            PropertyChange::Type(values(
                NodeKind::Integer {
                    required: false,
                    positive: false,
                    min: Some(0),
                    max: Some(10),
                    unit: None,
                },
                float,
            )),
            PropertyChange::Required(values(false, true)),
            PropertyChange::Max(values(number(10.0), number(10.5))),
        ]
    );
    // The properties of other types don't compare.
    assert!(matches!(properties_of(&diff, &name)[..], [PropertyChange::Type(_)]));

    Ok(())
}

#[test]
fn a_date_given_a_time_keeps_its_bounds_compared() -> Result<(), SchemaError> {
    let day = |written: &str| written.parse().expect("the date is written out");
    let moment = |written: &str| written.parse().expect("the moment is written out");

    let mut published = blank();
    let born = published.add_node(
        labelled(
            "Born",
            NodeKind::Date {
                required: false,
                past: false,
                min: Some(day("1900-01-01")),
                max: None,
            },
        ),
        first(),
    )?;
    let arrival = published.add_node(
        labelled(
            "Arrival",
            NodeKind::Date {
                required: false,
                past: false,
                min: None,
                max: None,
            },
        ),
        first(),
    )?;

    let mut draft = published.clone();
    draft.update_node(
        &born,
        labelled(
            "Born",
            NodeKind::Date {
                required: false,
                past: true,
                min: Some(day("1900-01-01")),
                max: Some(day("2000-12-31")),
            },
        ),
        None,
    )?;
    draft.update_node(
        &arrival,
        labelled(
            "Arrival",
            NodeKind::DateTime {
                required: false,
                past: false,
                min: Some(moment("2024-05-10T09:00")),
                max: None,
            },
        ),
        None,
    )?;

    let diff = published.diff(&draft);

    assert_eq!(
        properties_of(&diff, &born),
        [
            PropertyChange::Past(values(false, true)),
            PropertyChange::Max(values(None, Some(Bound::Date(day("2000-12-31"))))),
        ]
    );
    assert!(matches!(
        properties_of(&diff, &arrival)[..],
        [PropertyChange::Type(_), PropertyChange::Min(_)]
    ));
    assert_eq!(
        serde_json::to_value(&properties_of(&diff, &arrival)[1]).expect("the change is written"),
        serde_json::json!({ "property": "min", "before": null, "after": "2024-05-10T09:00:00" })
    );

    Ok(())
}

#[test]
fn a_choice_given_several_options_keeps_its_options_compared() -> Result<(), SchemaError> {
    let mut published = blank();
    let languages = published.add_node(choice("Languages", vec![option("French"), option("Welsh")]), first())?;

    let Some([french, welsh]) = published
        .node(&languages)
        .and_then(|node| node.attributes.kind.inline_options())
    else {
        panic!("expected a choice with two inline options");
    };
    let several = NodeKind::ChoiceList {
        required: true,
        options: ChoiceOptions::inline([french.option.clone(), option("Breton")]),
    };
    let before = published
        .node(&languages)
        .expect("the node exists")
        .attributes
        .kind
        .clone();
    let welsh = welsh.option.label.clone();

    let mut draft = published.clone();
    draft.update_node(&languages, labelled("Languages", several), None)?;
    let after = draft.node(&languages).expect("the node exists").attributes.kind.clone();

    assert_eq!(
        properties_of(&published.diff(&draft), &languages),
        [
            PropertyChange::Type(values(before, after)),
            PropertyChange::Required(values(false, true)),
            PropertyChange::OptionAdded {
                label: "Breton".to_owned()
            },
            PropertyChange::OptionRemoved { label: welsh },
        ]
    );

    Ok(())
}

#[test]
fn the_options_of_a_choice_are_followed_by_their_ids() -> Result<(), SchemaError> {
    let mut published = blank();
    let colour = published.add_node(
        choice("Colour", vec![option("Red"), option("Gren"), option("Blue")]),
        first(),
    )?;

    let NodeKind::Choice {
        options: ChoiceOptions::Inline { items, .. },
        ..
    } = &published.node(&colour).expect("the node exists").attributes.kind
    else {
        panic!("expected a choice with inline options");
    };
    let [red, green, blue] = items.as_slice() else {
        panic!("expected three options");
    };

    let renamed = ChoiceOption {
        label: "Green".to_owned(),
        ..green.option.clone()
    };
    let valued = ChoiceOption {
        value: Some("b".to_owned()),
        ..blue.option.clone()
    };

    // Red is gone, the other two swapped places, and Yellow came last.
    let mut draft = published.clone();
    draft.update_node(&colour, choice("Colour", vec![valued, renamed, option("Yellow")]), None)?;

    assert_eq!(
        properties_of(&published.diff(&draft), &colour),
        [
            PropertyChange::OptionValue {
                label: "Blue".to_owned(),
                before: None,
                after: Some("b".to_owned()),
            },
            PropertyChange::OptionLabel(values("Gren".to_owned(), "Green".to_owned())),
            PropertyChange::OptionAdded {
                label: "Yellow".to_owned()
            },
            PropertyChange::OptionRemoved {
                label: "Red".to_owned()
            },
            PropertyChange::OptionsReordered,
        ]
    );

    // An option that comes or goes leaves the others in their order.
    let mut shorter = published.clone();
    shorter.update_node(
        &colour,
        choice("Colour", vec![option("Black"), red.option.clone(), blue.option.clone()]),
        None,
    )?;

    assert_eq!(
        properties_of(&published.diff(&shorter), &colour),
        [
            PropertyChange::OptionAdded {
                label: "Black".to_owned()
            },
            PropertyChange::OptionRemoved {
                label: "Gren".to_owned()
            },
        ]
    );

    Ok(())
}

#[test]
fn the_options_an_option_set_keeps_are_told_by_whoever_compares_them() -> Result<(), SchemaError> {
    let mut published = blank();
    let country = published.add_node(choice("Country", vec![option("France")]), first())?;
    let name = published.add_node(choice("Title", vec![option("Dr")]), after(&country))?;

    let mut draft = published.clone();
    let set = ChoiceOptions::OptionSet {
        option_set_id: Uuid::from_bytes([7; 16]),
        version: 1,
        fills: Vec::new(),
    };
    let mut kept = choice("Country", Vec::new());
    kept.kind.set_options(set.clone());
    draft.update_node(&country, kept, None)?;
    draft.update_node(
        &name,
        choice("Title", vec![option("Dr"), option("Prof")]),
        Some(&published),
    )?;

    // The schemas only name the set: that the options are elsewhere is all they tell.
    assert_eq!(
        properties_of(&published.diff(&draft), &country),
        [PropertyChange::OptionsSource]
    );

    // Only the choice whose options a set keeps is left to whoever knows the set.
    let had = published.node(&country).and_then(|node| node.attributes.kind.options());
    assert_eq!(
        published.choices_compared(&draft),
        [(&country, had.expect("a choice"), &set)]
    );

    let told = vec![PropertyChange::OptionAdded {
        label: "Spain".to_owned(),
    }];
    let options = OptionChanges::from([(country.clone(), told.clone())]);
    assert_eq!(properties_of(&published.diff_with(&draft, &options), &country), told);

    // A set that keeps the options the choice had makes for the same form.
    let options = OptionChanges::from([(country.clone(), Vec::new())]);
    let diff = published.diff_with(&draft, &options);
    assert_eq!(diff.changes().len(), 1);
    assert_eq!(diff.changes()[0].id, name);

    Ok(())
}

#[test]
fn only_the_nodes_that_changed_places_are_moved() -> Result<(), SchemaError> {
    let (published, [identity, name, age, notes]) = form()?;

    // A node that comes or goes leaves the others where they were.
    let mut longer = published.clone();
    longer.add_node(text("Email"), first_in(&identity))?;

    assert_eq!(outline(&published.diff(&longer)), ["Identity/Email added"]);

    // Of two nodes that swapped places, one moved past the other.
    let mut swapped = published.clone();
    swapped.move_node(
        &name,
        Position {
            parent: Some(identity.clone()),
            after: Some(age.clone()),
        },
    )?;

    assert_eq!(outline(&published.diff(&swapped)).len(), 1);

    // To another node, with what it holds, which stays where it was in it.
    let mut nested = published.clone();
    let about = nested.add_node(section("About you"), first())?;
    nested.move_node(&identity, first_in(&about))?;
    nested.update_node(&notes, text("Remarks"), None)?;
    nested.move_node(&notes, first_in(&about))?;

    assert_eq!(
        outline(&published.diff(&nested)),
        [
            "About you added",
            "About you/Remarks moved and changed",
            "About you/Identity moved"
        ]
    );

    // Out of a node that is removed.
    let mut lifted = published.clone();
    lifted.remove_node(&identity, Children::Lift)?;

    assert_eq!(
        outline(&published.diff(&lifted)),
        ["Name moved", "Age moved", "Identity removed"]
    );

    Ok(())
}

#[test]
fn moving_a_node_past_many_moves_it_alone() -> Result<(), SchemaError> {
    let mut published = blank();
    let mut last = published.add_node(text("Field 0"), first())?;
    for index in 1..6 {
        last = published.add_node(text(&format!("Field {index}")), after(&last))?;
    }

    let mut draft = published.clone();
    draft.move_node(&last, first())?;

    assert_eq!(outline(&published.diff(&draft)), ["Field 5 moved"]);

    Ok(())
}

#[test]
fn a_condition_that_is_given_or_left_to_complete_is_a_change() -> Result<(), SchemaError> {
    let (published, [_, name, _, notes]) = form()?;
    let condition = |written| Condition::parse(&written).expect("the condition is well written");
    let named = DescribedCondition {
        condition: condition(json!(["present?", format!("node:{name}")])),
        sources: vec![ConditionSource {
            id: name.clone(),
            label: "Name".to_owned(),
            kind: text("Name").kind,
        }],
    };

    let mut draft = published.clone();
    draft.update_node(
        &notes,
        NodeAttributes {
            condition: Some(named.condition.clone()),
            ..text("Notes")
        },
        None,
    )?;

    assert_eq!(
        properties_of(&published.diff(&draft), &notes),
        [PropertyChange::Condition(values(None, Some(named.clone())))]
    );

    let published = draft.clone();
    draft.remove_node(&name, Children::Restrict)?;
    let diff = published.diff(&draft);

    // The node that lost its source changed with the removal, though nothing changed it.
    assert_eq!(outline(&diff), ["Notes changed", "Identity/Name removed"]);
    assert_eq!(
        properties_of(&diff, &notes),
        [PropertyChange::Condition(values(
            Some(named.clone()),
            Some(DescribedCondition {
                condition: condition(json!(["present?", null])),
                sources: Vec::new(),
            })
        ))]
    );

    // Its source under another name is the same condition: the field is what changed.
    let mut renamed = published.clone();
    renamed.update_node(&name, text("Full name"), None)?;

    assert_eq!(outline(&published.diff(&renamed)), ["Identity/Full name changed"]);

    // A node that comes with a condition comes with the fields it looks at.
    let mut extended = published.clone();
    let closing = extended.add_node(
        NodeAttributes {
            condition: Some(named.condition.clone()),
            ..text("Closing")
        },
        after(&notes),
    )?;
    let diff = published.diff(&extended);
    let added = diff.changes().iter().find(|change| change.id == closing);

    assert_eq!(added.map(|change| &change.condition_sources), Some(&named.sources));

    Ok(())
}

#[test]
fn a_schema_is_complete_once_it_has_a_field_and_holds_no_empty_node() -> Result<(), SchemaError> {
    assert_eq!(Schema::default().issues(now()), [SchemaIssue::NoFields]);

    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let address = schema.add_node(labelled("Addresses", NodeKind::Repetition), after(&identity))?;
    let empty = |id: &NodeId, label: &str| SchemaIssue::EmptyContainer {
        id: id.clone(),
        label: label.to_owned(),
    };

    assert_eq!(
        schema.issues(now()),
        [
            SchemaIssue::NoFields,
            empty(&identity, "Identity"),
            empty(&address, "Addresses")
        ]
    );

    schema.add_node(text("Name"), first_in(&identity))?;

    assert_eq!(schema.issues(now()), [empty(&address, "Addresses")]);

    schema.add_node(text("Street"), first_in(&address))?;

    assert_eq!(schema.issues(now()), []);

    Ok(())
}
