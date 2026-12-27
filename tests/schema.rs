use std::collections::HashSet;

use app::models::Schema;
use app::models::schema::{
    Audience, Children, ChoiceOption, ChoiceOptions, Node, NodeAttributes, NodeId, NodeKind, NoticeLevel, OptionId,
    Position, SchemaError, Unit,
};
use serde_json::json;

use crate::support;

use support::{after, blank, first, on_page, page};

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

fn for_reviewers(attributes: NodeAttributes) -> NodeAttributes {
    NodeAttributes {
        audience: Audience::Reviewers,
        ..attributes
    }
}

fn audience_of(schema: &Schema, id: &NodeId) -> Audience {
    schema.node(id).expect("the node exists").attributes.audience
}

fn section(label: &str) -> NodeAttributes {
    labelled(label, NodeKind::Section)
}

fn repetition(label: &str) -> NodeAttributes {
    labelled(label, NodeKind::Repetition)
}

fn field_set(label: &str) -> NodeAttributes {
    labelled(label, NodeKind::FieldSet)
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

fn text_long(label: &str, max_length: Option<u32>) -> NodeAttributes {
    labelled(
        label,
        NodeKind::TextLong {
            required: false,
            max_length,
        },
    )
}

fn integer(label: &str, min: Option<i64>, max: Option<i64>) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Integer {
            required: false,
            positive: false,
            min,
            max,
            unit: None,
        },
    )
}

fn float(label: &str, min: Option<f64>, max: Option<f64>) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Float {
            required: false,
            positive: false,
            min,
            max,
            unit: None,
        },
    )
}

/// The number, counted in the unit.
fn counted_in(unit: Unit, mut number: NodeAttributes) -> NodeAttributes {
    if let NodeKind::Integer { unit: counted, .. } | NodeKind::Float { unit: counted, .. } = &mut number.kind {
        *counted = Some(unit);
    }

    number
}

fn date(label: &str, min: Option<&str>, max: Option<&str>) -> NodeAttributes {
    let day = |written: &str| written.parse().expect("the date is written out");

    labelled(
        label,
        NodeKind::Date {
            required: false,
            past: false,
            min: min.map(day),
            max: max.map(day),
        },
    )
}

fn datetime(label: &str, min: Option<&str>, max: Option<&str>) -> NodeAttributes {
    let moment = |written: &str| written.parse().expect("the moment is written out");

    labelled(
        label,
        NodeKind::DateTime {
            required: false,
            past: false,
            min: min.map(moment),
            max: max.map(moment),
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

fn choice_list(label: &str, items: Vec<ChoiceOption>) -> NodeAttributes {
    labelled(
        label,
        NodeKind::ChoiceList {
            required: false,
            options: ChoiceOptions::inline(items),
        },
    )
}

fn new_option(label: &str) -> ChoiceOption {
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

fn after_in(parent: &NodeId, sibling: &NodeId) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: Some(sibling.clone()),
    }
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

fn options_of(schema: &Schema, id: &NodeId) -> Vec<ChoiceOption> {
    let kind = &schema.node(id).expect("the node exists").attributes.kind;

    match kind.inline_options() {
        Some(options) => options.iter().map(|item| item.option.clone()).collect(),
        None => panic!("expected a choice with inline options, got {kind:?}"),
    }
}

#[test]
fn ids_look_alike_and_follow_a_fixed_order() -> Result<(), SchemaError> {
    let mut schema = blank();

    let ids = [
        page(),
        schema.add_node(text("One"), first())?,
        schema.add_node(text("Two"), first())?,
    ];

    assert_eq!(ids.each_ref().map(NodeId::as_str), ["cbms", "r574", "dzvh"]);

    Ok(())
}

#[test]
fn ids_get_longer_as_they_run_out() -> Result<(), SchemaError> {
    let mut schema = Schema::default();
    let mut options = vec![new_option("Town"); 600_000];

    schema.identify(&mut options)?;

    let ids: Vec<&str> = options.iter().map(|option| option.id.as_str()).collect();
    let (short, longer) = ids.split_at(540_000);

    assert!(short.iter().all(|id| id.len() == 4));
    assert!(longer.iter().all(|id| id.len() == 5));
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());

    // The longest are the last: a schema has handed out fifteen billion ids by then.
    let mut schema: Schema =
        serde_json::from_value(json!({ "next_id": 15_082_739_999u64, "nodes": [] })).expect("a schema");

    assert_eq!(
        schema
            .add_node(labelled("Last", NodeKind::Page), Position::default())?
            .as_str(),
        "zztbj0d"
    );
    assert_eq!(
        schema.add_node(labelled("One too many", NodeKind::Page), Position::default()),
        Err(SchemaError::OutOfIds)
    );

    Ok(())
}

#[test]
fn the_id_of_a_removed_node_is_not_handed_out_again() -> Result<(), SchemaError> {
    let mut schema = blank();

    let removed = schema.add_node(text("Name"), first())?;
    schema.remove_node(&removed, Children::Restrict)?;

    assert_ne!(schema.add_node(text("Name"), first())?, removed);

    Ok(())
}

#[test]
fn a_node_is_added_first_or_after_a_sibling() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    schema.add_node(text("Age"), after_in(&identity, &name))?;
    schema.add_node(text("Title"), first_in(&identity))?;
    schema.add_node(text("Notes"), after(&identity))?;
    schema.add_node(text("Welcome"), first())?;

    assert_eq!(outline(on_page(&schema)), "Welcome Identity[Title Name Age] Notes");

    Ok(())
}

#[test]
fn a_node_is_only_added_where_there_is_a_place_for_it() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    let notes = schema.add_node(text("Notes"), first())?;
    let gone = schema.remove_node(&notes, Children::Restrict)?.0.id;

    assert_eq!(
        schema.add_node(text("Age"), first_in(&name)),
        Err(SchemaError::NotAContainer)
    );
    assert_eq!(
        schema.add_node(text("Age"), after(&name)),
        Err(SchemaError::NotASibling)
    );
    assert_eq!(
        schema.add_node(text("Age"), first_in(&gone)),
        Err(SchemaError::ParentNotFound(gone.clone()))
    );
    assert_eq!(
        schema.move_node(&name, first_in(&gone)),
        Err(SchemaError::ParentNotFound(gone))
    );

    Ok(())
}

#[test]
fn a_mutation_that_is_refused_changes_nothing() -> Result<(), SchemaError> {
    let mut schema = blank();

    schema.add_node(text("Name"), first())?;
    let before = schema.clone();

    assert_eq!(schema.add_node(text(" "), first()), Err(SchemaError::BlankLabel));
    assert_eq!(schema, before);

    Ok(())
}

#[test]
fn updating_a_node_replaces_its_attributes() -> Result<(), SchemaError> {
    let mut schema = blank();
    let id = schema.add_node(text("Name"), first())?;

    let attributes = NodeAttributes {
        description: Some("As written on your passport.".to_owned()),
        ..labelled(
            "Full name",
            NodeKind::Text {
                required: true,
                max_length: Some(80),
            },
        )
    };
    schema.update_node(&id, attributes.clone(), None)?;

    assert_eq!(schema.node(&id).map(|node| &node.attributes), Some(&attributes));

    Ok(())
}

#[test]
fn a_change_prepared_from_what_a_node_was_is_refused() -> Result<(), SchemaError> {
    let mut schema = blank();
    let name = schema.add_node(text("Name"), first())?;

    schema.check_edits(&name, 0)?;
    schema.update_node(&name, text("Full name"), None)?;

    assert_eq!(schema.check_edits(&name, 0), Err(SchemaError::NodeChanged));
    schema.check_edits(&name, 1)?;

    // Moving a node leaves what it is alone.
    let identity = schema.add_node(section("Identity"), first())?;
    schema.move_node(&name, first_in(&identity))?;
    schema.check_edits(&name, 1)?;

    Ok(())
}

#[test]
fn texts_lose_the_space_around_them() -> Result<(), SchemaError> {
    let mut schema = blank();
    let spaced = |description: &str| NodeAttributes {
        description: Some(description.to_owned()),
        ..choice(
            " Status ",
            vec![ChoiceOption {
                value: Some(" single ".to_owned()),
                ..new_option(" Not married ")
            }],
        )
    };

    let id = schema.add_node(spaced("  "), first())?;
    let node = schema.node(&id).expect("the node exists");
    let [option] = options_of(&schema, &id).try_into().expect("one option");

    assert_eq!(node.attributes.label, "Status");
    assert_eq!(node.attributes.description, None);
    assert_eq!(option.label, "Not married");
    assert_eq!(option.value.as_deref(), Some("single"));

    schema.update_node(&id, spaced(" Today. "), None)?;
    let node = schema.node(&id).expect("the node exists");

    assert_eq!(node.attributes.description.as_deref(), Some("Today."));

    Ok(())
}

#[test]
fn a_field_in_the_draft_only_takes_any_type_of_field_in_place() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let age = schema.add_node(text("Age"), first_in(&identity))?;

    schema.update_node(&age, choice("Age", vec![new_option("Adult")]), None)?;
    assert_eq!(options_of(&schema, &age).len(), 1);

    schema.update_node(&age, labelled("Age", NodeKind::Boolean { required: true }), None)?;
    schema.update_node(&age, integer("Age", Some(0), None), None)?;

    assert_eq!(
        schema.node(&age).map(|node| &node.attributes),
        Some(&integer("Age", Some(0), None))
    );
    assert_eq!(outline(on_page(&schema)), "Identity[Age]");

    Ok(())
}

#[test]
fn sections_notices_and_repetitions_keep_their_type() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let notice = labelled(
        "Read this",
        NodeKind::Notice {
            level: NoticeLevel::Info,
        },
    );
    let warning = schema.add_node(notice, first())?;
    let name = schema.add_node(text("Name"), first())?;

    assert_eq!(
        schema.update_node(&identity, repetition("Identity"), None),
        Err(SchemaError::TypeChange)
    );
    assert_eq!(
        schema.update_node(&warning, text("Read this"), None),
        Err(SchemaError::TypeChange)
    );
    assert_eq!(
        schema.update_node(&name, section("Name"), None),
        Err(SchemaError::TypeChange)
    );

    Ok(())
}

#[test]
fn a_decimal_number_keeps_three_decimals() -> Result<(), SchemaError> {
    let mut schema = blank();

    for bound in [0.0, -0.125, 0.1, 19.999, 1e15, 4_503_599_627_370_496.5] {
        schema.add_node(float("Ratio", Some(bound), None), first())?;
    }

    Ok(())
}

#[test]
fn attributes_have_to_make_sense() {
    let mut schema = blank();

    let zero_length = labelled(
        "Name",
        NodeKind::Text {
            required: false,
            max_length: Some(0),
        },
    );
    let endless = float("Ratio", None, Some(f64::INFINITY));

    assert_eq!(
        schema.add_node(zero_length, first()),
        Err(SchemaError::MaxLengthOutOfRange)
    );
    assert_eq!(
        schema.add_node(integer("Age", Some(10), Some(1)), first()),
        Err(SchemaError::MinAboveMax)
    );
    assert_eq!(
        schema.add_node(integer("Age", None, Some(i64::MAX)), first()),
        Err(SchemaError::BoundOutOfRange)
    );
    assert_eq!(schema.add_node(endless, first()), Err(SchemaError::BoundOutOfRange));
    assert_eq!(
        schema.add_node(float("Ratio", Some(0.1234), None), first()),
        Err(SchemaError::TooManyDecimals)
    );
    assert_eq!(
        schema.add_node(float("Ratio", None, Some(-1e-7)), first()),
        Err(SchemaError::TooManyDecimals)
    );
    assert_eq!(
        schema.add_node(choice("Status", vec![new_option("")]), first()),
        Err(SchemaError::BlankOptionLabel)
    );
}

#[test]
fn new_options_are_given_ids_and_the_others_keep_theirs() -> Result<(), SchemaError> {
    let mut schema = blank();

    let id = schema.add_node(
        choice("Status", vec![new_option("Single"), new_option("Married")]),
        first(),
    )?;
    let [single, married] = options_of(&schema, &id).try_into().expect("two options");

    assert_ne!(single.id, OptionId::default());
    assert_ne!(single.id, married.id);

    let wed = ChoiceOption {
        label: "Wed".to_owned(),
        ..married.clone()
    };
    schema.update_node(&id, choice("Status", vec![wed.clone(), new_option("Widowed")]), None)?;
    let [first_option, widowed] = options_of(&schema, &id).try_into().expect("two options");

    assert_eq!(first_option, wed);
    assert!(![OptionId::default(), single.id, married.id].contains(&widowed.id));

    Ok(())
}

#[test]
fn an_option_only_comes_with_an_id_the_node_gave_it() -> Result<(), SchemaError> {
    let mut schema = blank();

    let status = schema.add_node(choice("Status", vec![new_option("Single")]), first())?;
    let [single] = options_of(&schema, &status).try_into().expect("one option");

    assert_eq!(
        schema.add_node(choice("Other", vec![single.clone()]), first()),
        Err(SchemaError::UnknownOption(single.id.clone()))
    );
    assert_eq!(
        schema.update_node(&status, choice("Status", vec![single.clone(), single.clone()]), None),
        Err(SchemaError::DuplicateOption(single.id))
    );

    Ok(())
}

#[test]
fn a_published_choice_takes_its_options_back() -> Result<(), SchemaError> {
    let mut published = blank();
    let status = published.add_node(
        choice("Status", vec![new_option("Single"), new_option("Married")]),
        first(),
    )?;
    let options = options_of(&published, &status);
    let mut draft = published.clone();

    draft.update_node(&status, text("Status"), Some(&published))?;
    assert_eq!(
        draft.update_node(&status, choice("Status", options.clone()), None),
        Err(SchemaError::UnknownOption(options[0].id.clone()))
    );
    draft.update_node(&status, choice("Status", options.clone()), Some(&published))?;
    assert_eq!(options_of(&draft, &status), options);
    assert!(published.diff(&draft).is_empty());

    // One that was only dropped comes back too.
    draft.update_node(&status, choice("Status", options[..1].to_vec()), Some(&published))?;
    draft.update_node(&status, choice("Status", options.clone()), Some(&published))?;
    assert_eq!(options_of(&draft, &status), options);

    Ok(())
}

#[test]
fn the_options_of_a_choice_are_told_apart_by_label_and_by_value() -> Result<(), SchemaError> {
    let mut schema = blank();
    let valued = |label: &str, value: &str| ChoiceOption {
        value: Some(value.to_owned()),
        ..new_option(label)
    };

    assert_eq!(
        schema.add_node(
            choice("Status", vec![new_option("Single"), new_option(" Single ")]),
            first()
        ),
        Err(SchemaError::DuplicateOptionLabel("Single".to_owned()))
    );
    assert_eq!(
        schema.add_node(
            choice("Status", vec![valued("Single", "s"), valued("Separated", "s")]),
            first()
        ),
        Err(SchemaError::DuplicateOptionValue("s".to_owned()))
    );

    schema.add_node(
        choice(
            "Status",
            vec![valued("Single", "s"), new_option("Married"), new_option("Widowed")],
        ),
        first(),
    )?;
    schema.add_node(choice("Former status", vec![valued("Single", "s")]), first())?;

    // A value left blank is none, as it is to an option set and to an import.
    let blank = vec![valued("Single", " "), valued("Married", "")];
    let id = schema.add_node(choice("Status then", blank), first())?;

    assert!(options_of(&schema, &id).iter().all(|option| option.value.is_none()));

    Ok(())
}

#[test]
fn a_schema_holds_a_limited_number_of_nodes() -> Result<(), SchemaError> {
    let mut schema = blank();
    let section = schema.add_node(section("Identity"), first())?;

    // Besides the page and the section.
    for number in 2..Schema::MAX_NODES {
        schema.add_node(text(&format!("Field {number}")), first_in(&section))?;
    }

    assert_eq!(
        schema.add_node(text("One too many"), first()),
        Err(SchemaError::TooManyNodes)
    );

    schema.remove_node(&section, Children::Lift)?;
    schema.add_node(text("In its place"), first())?;

    Ok(())
}

#[test]
fn a_schema_holds_a_limited_amount_of_text() -> Result<(), SchemaError> {
    let described = |length: usize| NodeAttributes {
        description: Some("a".repeat(length)),
        ..text("Notes")
    };
    let mut schema = blank();
    let notes = schema.add_node(described(Schema::MAX_SIZE / 2), first())?;
    let before = schema.clone();

    assert_eq!(
        schema.add_node(described(Schema::MAX_SIZE / 2), first()),
        Err(SchemaError::TooLarge)
    );
    assert_eq!(
        schema.update_node(&notes, described(Schema::MAX_SIZE), None),
        Err(SchemaError::TooLarge)
    );
    assert_eq!(schema, before);

    Ok(())
}

#[test]
fn a_choice_lists_a_limited_number_of_options_itself() {
    let mut schema = blank();
    let options = |count| {
        (0..count)
            .map(|number| new_option(&format!("Option {number}")))
            .collect()
    };

    assert_eq!(
        schema.add_node(choice("Town", options(0)), first()),
        Err(SchemaError::NoOptions)
    );
    assert_eq!(
        schema.add_node(choice("Town", options(Schema::MAX_INLINE_OPTIONS + 1)), first()),
        Err(SchemaError::TooManyOptions)
    );
    assert!(
        schema
            .add_node(choice("Town", options(Schema::MAX_INLINE_OPTIONS)), first())
            .is_ok()
    );
}

#[test]
fn a_node_moves_with_what_it_holds() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    let age = schema.add_node(text("Age"), after_in(&identity, &name))?;
    let contact = schema.add_node(section("Contact"), after(&identity))?;

    schema.move_node(&name, after_in(&identity, &age))?;
    assert_eq!(outline(on_page(&schema)), "Identity[Age Name] Contact");

    schema.move_node(&age, first_in(&contact))?;
    assert_eq!(outline(on_page(&schema)), "Identity[Name] Contact[Age]");

    schema.move_node(&contact, first_in(&identity))?;
    assert_eq!(outline(on_page(&schema)), "Identity[Contact[Age] Name]");

    schema.move_node(&contact, first())?;
    assert_eq!(outline(on_page(&schema)), "Contact[Age] Identity[Name]");

    Ok(())
}

#[test]
fn a_node_cannot_move_into_itself() -> Result<(), SchemaError> {
    let mut schema = blank();

    let outer = schema.add_node(section("Outer"), first())?;
    let inner = schema.add_node(section("Inner"), first_in(&outer))?;

    assert_eq!(schema.move_node(&outer, first_in(&outer)), Err(SchemaError::IntoItself));
    assert_eq!(schema.move_node(&outer, first_in(&inner)), Err(SchemaError::IntoItself));

    Ok(())
}

#[test]
fn a_node_stays_on_its_side_of_a_repetition() -> Result<(), SchemaError> {
    let mut schema = blank();

    let name = schema.add_node(text("Name"), first())?;
    let children = schema.add_node(repetition("Children"), first())?;
    let child = schema.add_node(text("Child"), first_in(&children))?;
    let school = schema.add_node(section("School"), first_in(&children))?;
    let pets = schema.add_node(repetition("Pets"), first())?;

    assert_eq!(
        schema.move_node(&name, first_in(&children)),
        Err(SchemaError::CrossesRepetition)
    );
    assert_eq!(schema.move_node(&child, first()), Err(SchemaError::CrossesRepetition));
    assert_eq!(
        schema.move_node(&child, first_in(&pets)),
        Err(SchemaError::CrossesRepetition)
    );

    schema.move_node(&child, first_in(&school))?;
    assert_eq!(outline(on_page(&schema)), "Pets Children[School[Child]] Name");

    Ok(())
}

#[test]
fn sections_nest_three_deep_and_one_deep_in_a_repetition() -> Result<(), SchemaError> {
    let mut schema = blank();

    let one = schema.add_node(section("One"), first())?;
    let two = schema.add_node(section("Two"), first_in(&one))?;
    let three = schema.add_node(section("Three"), first_in(&two))?;
    let repeated = schema.add_node(repetition("Repeated"), first_in(&three))?;
    let within = schema.add_node(section("Within"), first_in(&repeated))?;
    schema.add_node(text("Name"), first_in(&within))?;

    assert_eq!(
        schema.add_node(section("Four"), first_in(&three)),
        Err(SchemaError::TooDeep)
    );
    assert_eq!(
        schema.add_node(section("Deeper"), first_in(&within)),
        Err(SchemaError::TooDeep)
    );

    Ok(())
}

#[test]
fn moving_sections_keeps_them_within_the_depth() -> Result<(), SchemaError> {
    let mut schema = blank();

    let one = schema.add_node(section("One"), first())?;
    let two = schema.add_node(section("Two"), first_in(&one))?;
    let three = schema.add_node(section("Three"), first_in(&two))?;
    let other = schema.add_node(section("Other"), first())?;
    schema.add_node(section("Nested"), first_in(&other))?;

    assert_eq!(schema.move_node(&other, first_in(&two)), Err(SchemaError::TooDeep));
    assert_eq!(schema.move_node(&other, first_in(&three)), Err(SchemaError::TooDeep));

    Ok(())
}

#[test]
fn a_repetition_holds_no_repetition() -> Result<(), SchemaError> {
    let mut schema = blank();

    let children = schema.add_node(repetition("Children"), first())?;
    let school = schema.add_node(section("School"), first_in(&children))?;

    assert_eq!(
        schema.add_node(repetition("Teachers"), first_in(&school)),
        Err(SchemaError::NestedRepetition)
    );

    Ok(())
}

#[test]
fn a_field_set_goes_anywhere_but_in_another() -> Result<(), SchemaError> {
    let mut schema = blank();

    let one = schema.add_node(section("One"), first())?;
    let two = schema.add_node(section("Two"), first_in(&one))?;
    let three = schema.add_node(section("Three"), first_in(&two))?;
    let repeated = schema.add_node(repetition("Repeated"), first_in(&three))?;
    let within = schema.add_node(section("Within"), first_in(&repeated))?;

    // It isn't counted among the sections, so it goes in the deepest ones too.
    for parent in [&page(), &three, &repeated, &within] {
        let address = schema.add_node(field_set("Address"), first_in(parent))?;
        schema.add_node(text("City"), first_in(&address))?;
        let advice = NodeKind::Notice {
            level: NoticeLevel::Info,
        };
        schema.add_node(labelled("Advice", advice), first_in(&address))?;

        for container in [section("Section"), repetition("Repetition"), field_set("Field set")] {
            assert_eq!(
                schema.add_node(container, first_in(&address)),
                Err(SchemaError::ContainerInFieldSet)
            );
        }
    }

    Ok(())
}

#[test]
fn only_fields_and_notices_move_into_a_field_set() -> Result<(), SchemaError> {
    let mut schema = blank();

    let address = schema.add_node(field_set("Address"), first())?;
    let city = schema.add_node(text("City"), after(&address))?;
    let other = schema.add_node(section("Other"), after(&city))?;

    assert_eq!(
        schema.move_node(&other, first_in(&address)),
        Err(SchemaError::ContainerInFieldSet)
    );
    schema.move_node(&city, first_in(&address))?;
    schema.move_node(&address, first_in(&other))?;
    assert_eq!(outline(on_page(&schema)), "Other[Address[City]]");

    schema.remove_node(&address, Children::Lift)?;
    assert_eq!(outline(on_page(&schema)), "Other[City]");

    Ok(())
}

#[test]
fn what_a_node_for_the_reviewers_holds_is_for_them_too() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    let rating = schema.add_node(for_reviewers(text("Rating")), first_in(&identity))?;
    let review = schema.add_node(for_reviewers(section("Review")), first())?;
    let verdict = schema.add_node(text("Verdict"), first_in(&review))?;

    assert_eq!(audience_of(&schema, &identity), Audience::Everyone);
    assert_eq!(audience_of(&schema, &name), Audience::Everyone);
    assert_eq!(audience_of(&schema, &rating), Audience::Reviewers);
    assert_eq!(audience_of(&schema, &verdict), Audience::Reviewers);

    schema.update_node(&verdict, text("Verdict"), None)?;
    assert_eq!(audience_of(&schema, &verdict), Audience::Reviewers);

    schema.move_node(&name, first_in(&review))?;
    assert_eq!(audience_of(&schema, &name), Audience::Reviewers);

    schema.update_node(&identity, for_reviewers(section("Identity")), None)?;
    schema.update_node(&identity, section("Identity"), None)?;
    assert_eq!(audience_of(&schema, &identity), Audience::Everyone);
    assert_eq!(audience_of(&schema, &rating), Audience::Reviewers);

    Ok(())
}

#[test]
fn a_node_for_the_reviewers_stays_theirs_out_of_what_held_it() -> Result<(), SchemaError> {
    let mut schema = blank();

    let review = schema.add_node(for_reviewers(section("Review")), first())?;
    let verdict = schema.add_node(text("Verdict"), first_in(&review))?;
    let notes = schema.add_node(text("Notes"), after_in(&review, &verdict))?;

    schema.move_node(&verdict, first())?;
    schema.remove_node(&review, Children::Lift)?;

    assert_eq!(outline(on_page(&schema)), "Verdict Notes");
    assert_eq!(audience_of(&schema, &verdict), Audience::Reviewers);
    assert_eq!(audience_of(&schema, &notes), Audience::Reviewers);

    schema.update_node(&verdict, text("Verdict"), None)?;
    assert_eq!(audience_of(&schema, &verdict), Audience::Everyone);

    Ok(())
}

#[test]
fn a_form_opened_before_its_node_was_kept_to_the_reviewers_does_not_open_it_again() -> Result<(), SchemaError> {
    let mut schema = blank();
    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    let notes = schema.add_node(text("Notes"), first())?;

    // Kept to them with the section that holds it, and then by going to it.
    schema.update_node(&identity, for_reviewers(section("Identity")), None)?;
    schema.move_node(&notes, first_in(&identity))?;

    for node in [&name, &notes] {
        schema.move_node(node, first())?;

        assert_eq!(audience_of(&schema, node), Audience::Reviewers);
        assert_eq!(schema.check_edits(node, 0), Err(SchemaError::NodeChanged));
    }

    Ok(())
}

#[test]
fn a_node_published_for_the_reviewers_is_not_opened_to_everyone() -> Result<(), SchemaError> {
    let mut published = blank();
    let rating = published.add_node(for_reviewers(text("Rating")), first())?;
    let name = published.add_node(text("Name"), first())?;

    let mut draft = published.clone();

    assert_eq!(
        draft.update_node(&rating, text("Rating"), Some(&published)),
        Err(SchemaError::AudienceWidened)
    );
    draft.update_node(&rating, for_reviewers(text("Score")), Some(&published))?;

    draft.update_node(&name, for_reviewers(text("Name")), Some(&published))?;
    draft.update_node(&name, text("Name"), Some(&published))?;
    assert_eq!(audience_of(&draft, &name), Audience::Everyone);

    Ok(())
}

#[test]
fn what_a_repetition_holds_is_not_lifted_out_of_it() -> Result<(), SchemaError> {
    let mut schema = blank();

    let children = schema.add_node(repetition("Children"), first())?;
    schema.add_node(text("Child"), first_in(&children))?;
    let pets = schema.add_node(repetition("Pets"), first())?;

    assert_eq!(
        schema.remove_node(&children, Children::Lift),
        Err(SchemaError::CrossesRepetition)
    );
    assert_eq!(outline(on_page(&schema)), "Pets Children[Child]");

    schema.remove_node(&pets, Children::Lift)?;
    assert_eq!(outline(on_page(&schema)), "Children[Child]");

    Ok(())
}

#[test]
fn a_published_text_only_becomes_the_other_type_of_text() -> Result<(), SchemaError> {
    let mut published = blank();
    let name = published.add_node(text("Name"), first())?;
    let story = published.add_node(text_long("Story", Some(2000)), first())?;
    let age = published.add_node(integer("Age", None, None), first())?;

    let mut draft = published.clone();
    let published = Some(&published);

    draft.update_node(&name, text_long("Name", None), published)?;
    draft.update_node(&story, text("Story"), published)?;
    assert_eq!(
        draft.update_node(&name, integer("Name", None, None), published),
        Err(SchemaError::RetypeNotAllowed)
    );
    assert_eq!(
        draft.update_node(&story, integer("Story", None, None), published),
        Err(SchemaError::RetypeNotAllowed)
    );

    // Any field becomes text of either type, and goes from one to the other.
    draft.update_node(&age, text_long("Age", None), published)?;
    draft.update_node(&age, text("Age"), published)?;

    assert_eq!(
        draft.update_node(&story, text_long("Story", Some(0)), published),
        Err(SchemaError::MaxLengthOutOfRange)
    );

    let written = serde_json::to_value(on_page(&draft)).expect("the schema is written");

    assert_eq!(written[2]["type"], "text_long");

    Ok(())
}

#[test]
fn a_published_field_only_becomes_text_or_the_other_type_of_number() -> Result<(), SchemaError> {
    let mut published = blank();
    let age = published.add_node(integer("Age", Some(0), None), first())?;
    let born = published.add_node(
        labelled(
            "Born",
            NodeKind::Date {
                required: false,
                past: true,
                min: None,
                max: None,
            },
        ),
        first(),
    )?;
    let name = published.add_node(text("Name"), first())?;

    let mut draft = published.clone();
    let published = Some(&published);

    draft.update_node(&age, float("Age", Some(0.5), None), published)?;
    draft.update_node(&age, text("Age"), published)?;
    // Held to what it was published as, not to what it is by now.
    draft.update_node(&age, integer("Age", None, Some(120)), published)?;
    assert_eq!(
        draft.update_node(&age, choice("Age", vec![new_option("Adult")]), published),
        Err(SchemaError::RetypeNotAllowed)
    );

    draft.update_node(&born, text("Born"), published)?;
    assert_eq!(
        draft.update_node(&born, integer("Born", None, None), published),
        Err(SchemaError::RetypeNotAllowed)
    );

    assert_eq!(
        draft.update_node(&name, integer("Name", None, None), published),
        Err(SchemaError::RetypeNotAllowed)
    );

    Ok(())
}

#[test]
fn a_number_takes_any_unit_or_none_until_it_is_published_with_one() -> Result<(), SchemaError> {
    let mut published = blank();
    let height = published.add_node(integer("Height", Some(50), Some(250)), first())?;

    let mut draft = published.clone();
    let weight = draft.add_node(counted_in(Unit::Kilogram, float("Weight", None, None)), first())?;
    let published = Some(&published);

    draft.update_node(
        &weight,
        counted_in(Unit::Percent, float("Weight", None, None)),
        published,
    )?;
    draft.update_node(&weight, float("Weight", None, None), published)?;

    draft.update_node(
        &height,
        counted_in(Unit::Centimetre, integer("Height", None, None)),
        published,
    )?;
    // Held to what it was published with, not to what it has by now.
    draft.update_node(
        &height,
        counted_in(Unit::Year, integer("Height", None, None)),
        published,
    )?;
    draft.update_node(&height, integer("Height", Some(50), Some(250)), published)?;

    assert_eq!(
        draft.node(&height).map(|node| &node.attributes),
        Some(&integer("Height", Some(50), Some(250)))
    );

    Ok(())
}

#[test]
fn a_number_published_with_a_unit_keeps_one_it_converts_to() -> Result<(), SchemaError> {
    let mut published = blank();
    let height = published.add_node(counted_in(Unit::Centimetre, integer("Height", Some(50), None)), first())?;
    let share = published.add_node(counted_in(Unit::Percent, float("Share", None, None)), first())?;
    let stay = published.add_node(counted_in(Unit::Month, integer("Stay", None, None)), first())?;

    let mut draft = published.clone();
    let published = Some(&published);

    draft.update_node(
        &height,
        counted_in(Unit::Metre, integer("Height", Some(1), None)),
        published,
    )?;
    draft.update_node(
        &height,
        counted_in(Unit::Kilometre, float("Height", None, None)),
        published,
    )?;
    assert_eq!(
        draft.update_node(
            &height,
            counted_in(Unit::Kilogram, integer("Height", None, None)),
            published
        ),
        Err(SchemaError::UnitNotConvertible)
    );
    assert_eq!(
        draft.update_node(&height, integer("Height", None, None), published),
        Err(SchemaError::UnitRemoved)
    );

    // A text has no unit to keep, and the number it goes back to has.
    draft.update_node(&height, text("Height"), published)?;
    assert_eq!(
        draft.update_node(&height, float("Height", None, None), published),
        Err(SchemaError::UnitRemoved)
    );
    draft.update_node(
        &height,
        counted_in(Unit::Millimetre, float("Height", None, None)),
        published,
    )?;

    assert_eq!(
        draft.update_node(
            &share,
            counted_in(Unit::Centimetre, float("Share", None, None)),
            published
        ),
        Err(SchemaError::UnitNotConvertible)
    );

    draft.update_node(&stay, counted_in(Unit::Year, integer("Stay", None, None)), published)?;
    // A month is not worth a set number of days.
    assert_eq!(
        draft.update_node(&stay, counted_in(Unit::Day, integer("Stay", None, None)), published),
        Err(SchemaError::UnitNotConvertible)
    );

    Ok(())
}

#[test]
fn a_number_keeps_the_unit_it_was_first_published_with() -> Result<(), SchemaError> {
    let first_unit = |schema: &Schema, id: &NodeId| schema.node(id).expect("the node exists").first_unit;

    let mut published = blank();
    let height = published.add_node(integer("Height", None, None), first())?;
    let stay = published.add_node(counted_in(Unit::Month, integer("Stay", None, None)), first())?;
    let name = published.add_node(text("Name"), first())?;
    published.record_first_units();

    assert_eq!(first_unit(&published, &height), None);
    assert_eq!(first_unit(&published, &stay), Some(Unit::Month));
    assert_eq!(first_unit(&published, &name), None);

    // A number published without a unit is counted in the one it is next published with, not in
    // those it was given meanwhile.
    let mut draft = published.clone();
    draft.update_node(
        &height,
        counted_in(Unit::Kilogram, integer("Height", None, None)),
        Some(&published),
    )?;
    draft.update_node(
        &height,
        counted_in(Unit::Centimetre, integer("Height", None, None)),
        Some(&published),
    )?;
    assert_eq!(first_unit(&draft, &height), None);

    draft.record_first_units();
    assert_eq!(first_unit(&draft, &height), Some(Unit::Centimetre));

    // It keeps it whatever unit or type it is given afterwards.
    let published = draft.clone();
    draft.update_node(
        &height,
        counted_in(Unit::Metre, float("Height", None, None)),
        Some(&published),
    )?;
    draft.update_node(
        &stay,
        counted_in(Unit::Year, integer("Stay", None, None)),
        Some(&published),
    )?;
    draft.record_first_units();
    assert_eq!(first_unit(&draft, &height), Some(Unit::Centimetre));
    assert_eq!(first_unit(&draft, &stay), Some(Unit::Month));

    draft.update_node(&height, text("Height"), Some(&published))?;
    draft.record_first_units();
    assert_eq!(first_unit(&draft, &height), Some(Unit::Centimetre));

    Ok(())
}

#[test]
fn the_units_of_a_dimension_are_worth_each_other() {
    let worth = |unit: Unit, other: Unit| {
        assert!(unit.converts_to(other) && other.converts_to(unit));

        unit.ratio() / other.ratio()
    };

    assert_eq!(worth(Unit::Centimetre, Unit::Millimetre), 10);
    assert_eq!(worth(Unit::Metre, Unit::Centimetre), 100);
    assert_eq!(worth(Unit::Kilometre, Unit::Metre), 1000);
    assert_eq!(worth(Unit::Kilogram, Unit::Gram), 1000);
    assert_eq!(worth(Unit::Tonne, Unit::Kilogram), 1000);
    assert_eq!(worth(Unit::Hour, Unit::Minute), 60);
    assert_eq!(worth(Unit::Day, Unit::Hour), 24);
    assert_eq!(worth(Unit::Week, Unit::Day), 7);
    assert_eq!(worth(Unit::Year, Unit::Month), 12);
    assert_eq!(worth(Unit::Hectare, Unit::SquareMetre), 10_000);
    assert_eq!(worth(Unit::SquareKilometre, Unit::Hectare), 100);
    assert_eq!(worth(Unit::CubicMetre, Unit::Litre), 1000);

    for unit in Unit::ALL {
        let convertible = Unit::ALL.into_iter().filter(|other| unit.converts_to(*other));

        assert!(convertible.clone().all(|other| other.dimension() == unit.dimension()));
        // A percentage converts to nothing else.
        assert_eq!(convertible.count() == 1, unit == Unit::Percent);
    }
}

#[test]
fn a_number_is_written_with_its_unit() -> Result<(), serde_json::Error> {
    let area = counted_in(Unit::SquareMetre, float("Area", None, Some(120.5)));
    let written = serde_json::to_value(&area)?;

    assert_eq!(written["unit"], "m2");
    assert_eq!(serde_json::from_value::<NodeAttributes>(written)?, area);

    Ok(())
}

#[test]
fn a_published_date_only_becomes_text_or_a_date_with_a_time() -> Result<(), SchemaError> {
    let mut published = blank();
    let born = published.add_node(date("Born", Some("1900-01-01"), None), first())?;
    let arrival = published.add_node(datetime("Arrival", None, None), first())?;

    let mut draft = published.clone();
    let published = Some(&published);

    draft.update_node(&born, datetime("Born", Some("1900-01-01T00:00"), None), published)?;
    draft.update_node(&born, text("Born"), published)?;
    draft.update_node(&born, date("Born", None, None), published)?;
    assert_eq!(
        draft.update_node(&born, integer("Born", None, None), published),
        Err(SchemaError::RetypeNotAllowed)
    );

    draft.update_node(&arrival, date("Arrival", None, None), published)?;

    Ok(())
}

#[test]
fn a_choice_of_several_options_lists_them_as_a_choice_of_one_does() -> Result<(), SchemaError> {
    let mut schema = blank();

    assert_eq!(
        schema.add_node(choice_list("Languages", Vec::new()), first()),
        Err(SchemaError::NoOptions)
    );
    assert_eq!(
        schema.add_node(
            choice_list("Languages", vec![new_option("French"), new_option(" French ")]),
            first()
        ),
        Err(SchemaError::DuplicateOptionLabel("French".to_owned()))
    );

    let languages = schema.add_node(
        choice_list("Languages", vec![new_option(" French "), new_option("Welsh")]),
        first(),
    )?;
    let [french, welsh] = options_of(&schema, &languages).try_into().expect("two options");

    assert_eq!(french.label, "French");
    assert_ne!(french.id, OptionId::default());
    assert_ne!(french.id, welsh.id);

    let written = serde_json::to_value(on_page(&schema)).expect("the schema is written");

    assert_eq!(written[0]["type"], "choice_list");
    assert_eq!(written[0]["options"]["items"][1]["label"], "Welsh");

    Ok(())
}

#[test]
fn a_published_choice_only_becomes_text_or_the_other_type_of_choice() -> Result<(), SchemaError> {
    let mut published = blank();
    let languages = published.add_node(choice("Languages", vec![new_option("French")]), first())?;
    let status = published.add_node(choice_list("Status", vec![new_option("Single")]), first())?;
    let adult = published.add_node(labelled("Adult", NodeKind::Boolean { required: false }), first())?;

    let mut draft = published.clone();
    let published = Some(&published);
    let [french] = options_of(&draft, &languages).try_into().expect("one option");

    // Its options stay the ones they were.
    draft.update_node(
        &languages,
        choice_list("Languages", vec![french.clone(), new_option("Welsh")]),
        published,
    )?;
    assert_eq!(options_of(&draft, &languages)[0], french);

    draft.update_node(&languages, text("Languages"), published)?;
    draft.update_node(&languages, choice("Languages", vec![new_option("French")]), published)?;
    assert_eq!(
        draft.update_node(&languages, integer("Languages", None, None), published),
        Err(SchemaError::RetypeNotAllowed)
    );

    draft.update_node(&status, choice("Status", vec![new_option("Single")]), published)?;

    assert_eq!(
        draft.update_node(&adult, choice_list("Adult", vec![new_option("Yes")]), published),
        Err(SchemaError::RetypeNotAllowed)
    );

    Ok(())
}

#[test]
fn the_bounds_of_a_date_keep_their_order() -> Result<(), SchemaError> {
    let mut schema = blank();
    let born = schema.add_node(date("Born", Some("1900-01-01"), Some("2000-12-31")), first())?;
    let arrival = schema.add_node(datetime("Arrival", None, Some("2024-05-10T14:30")), first())?;

    assert_eq!(
        schema.update_node(&born, date("Born", Some("2001-01-01"), Some("2000-12-31")), None),
        Err(SchemaError::MinAboveMax)
    );
    assert_eq!(
        schema.update_node(
            &arrival,
            datetime("Arrival", Some("2024-05-10T14:31"), Some("2024-05-10T14:30")),
            None
        ),
        Err(SchemaError::MinAboveMax)
    );

    schema.update_node(&born, date("Born", Some("2000-12-31"), Some("2000-12-31")), None)?;

    Ok(())
}

#[test]
fn a_moment_is_kept_to_the_minute_in_no_time_zone() -> Result<(), SchemaError> {
    let mut schema = blank();
    let arrival = schema.add_node(datetime("Arrival", Some("2024-05-10T14:30:45.5"), None), first())?;
    let node = schema.node(&arrival).expect("the node exists");

    let written = serde_json::to_value(&node.attributes).expect("the node is written");

    assert_eq!(written["type"], "datetime");
    assert_eq!(written["min"], "2024-05-10T14:30:00");
    assert_eq!(written["max"], json!(null));

    Ok(())
}

#[test]
fn the_types_a_node_can_take_are_listed_against_the_published_schema() -> Result<(), SchemaError> {
    let mut published = blank();
    let age = published.add_node(integer("Age", None, None), first())?;
    let name = published.add_node(text("Name"), first())?;

    let mut draft = published.clone();
    let identity = draft.add_node(section("Identity"), first())?;
    let height = draft.add_node(text("Height"), first())?;

    let retypes = draft.retypes(Some(&published));

    assert_eq!(
        serde_json::to_value(&retypes[&age]).expect("types serialize"),
        json!(["text", "text_long", "float"])
    );
    assert_eq!(
        serde_json::to_value(&retypes[&height]).expect("types serialize"),
        json!([
            "text_long",
            "integer",
            "float",
            "date",
            "datetime",
            "boolean",
            "choice",
            "choice_list"
        ])
    );
    assert_eq!(
        serde_json::to_value(&retypes[&name]).expect("types serialize"),
        json!(["text_long"])
    );
    assert!(!retypes.contains_key(&identity));

    Ok(())
}

#[test]
fn a_node_that_holds_others_is_not_removed_without_a_say_on_them() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;

    assert_eq!(
        schema.remove_node(&identity, Children::default()),
        Err(SchemaError::NotEmpty)
    );
    assert_eq!(outline(on_page(&schema)), "Identity[Name]");

    schema.remove_node(&name, Children::Restrict)?;
    schema.remove_node(&identity, Children::Restrict)?;
    assert_eq!(outline(on_page(&schema)), "");

    Ok(())
}

#[test]
fn removing_a_node_can_remove_what_it_holds() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    schema.add_node(text("Notes"), after(&identity))?;

    let (removed, _) = schema.remove_node(&identity, Children::Remove)?;

    assert_eq!(outline(&[removed]), "Identity[Name]");
    assert_eq!(outline(on_page(&schema)), "Notes");
    assert_eq!(
        schema.remove_node(&name, Children::Remove),
        Err(SchemaError::NodeNotFound(name))
    );

    Ok(())
}

#[test]
fn removing_a_section_can_lift_what_it_holds_into_its_place() -> Result<(), SchemaError> {
    let mut schema = blank();

    let form = schema.add_node(section("Form"), first())?;
    let welcome = schema.add_node(text("Welcome"), first_in(&form))?;
    let identity = schema.add_node(section("Identity"), after_in(&form, &welcome))?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    schema.add_node(section("Address"), after_in(&identity, &name))?;
    schema.add_node(text("Notes"), after_in(&form, &identity))?;

    let (removed, _) = schema.remove_node(&identity, Children::Lift)?;

    assert_eq!(outline(&[removed]), "Identity");
    assert_eq!(outline(on_page(&schema)), "Form[Welcome Name Address Notes]");

    Ok(())
}

#[test]
fn a_schema_is_written_as_a_tree_of_typed_nodes() -> Result<(), Box<dyn std::error::Error>> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let status: NodeAttributes = serde_json::from_value(json!({
        "type": "choice",
        "label": "Status",
        "required": true,
        "options": { "source": "inline", "items": [{ "label": "Single", "value": "single" }, { "label": "Married" }] },
    }))?;
    schema.add_node(status, first_in(&identity))?;
    schema.add_node(
        NodeAttributes {
            description: Some("Answer for the whole household.".to_owned()),
            ..labelled(
                "Before you start",
                NodeKind::Notice {
                    level: NoticeLevel::Warning,
                },
            )
        },
        first(),
    )?;

    let written = serde_json::to_value(&schema)?;

    assert_eq!(
        written,
        json!({
            "next_id": 6,
            "nodes": [
                {
                    "id": "cbms",
                    "edits": 0,
                    "type": "page",
                    "label": "Page",
                    "description": null,
                    "audience": "everyone",
                    "children": [
                        {
                            "id": "vfpm",
                            "edits": 0,
                            "type": "notice",
                            "label": "Before you start",
                            "description": "Answer for the whole household.",
                            "audience": "everyone",
                            "level": "warning",
                            "children": [],
                        },
                        {
                            "id": "r574",
                            "edits": 0,
                            "type": "section",
                            "label": "Identity",
                            "description": null,
                            "audience": "everyone",
                            "children": [
                                {
                                    "id": "dzvh",
                                    "edits": 0,
                                    "type": "choice",
                                    "label": "Status",
                                    "description": null,
                                    "audience": "everyone",
                                    "required": true,
                                    "options": {
                                        "source": "inline",
                                        "items": [
                                            { "id": "stfw", "label": "Single", "value": "single" },
                                            { "id": "gn27", "label": "Married", "value": null },
                                        ],
                                    },
                                    "children": [],
                                },
                            ],
                        },
                    ],
                },
            ],
        })
    );
    assert_eq!(serde_json::from_value::<Schema>(written)?, schema);

    Ok(())
}

#[test]
fn a_schema_lists_what_there_is_to_fill_in() -> Result<(), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    let age = schema.add_node(integer("Age", None, None), after_in(&identity, &name))?;
    let jobs = schema.add_node(repetition("Jobs"), after_in(&identity, &age))?;
    let advice = labelled(
        "Latest first",
        NodeKind::Notice {
            level: NoticeLevel::Info,
        },
    );
    let advice = schema.add_node(advice, first_in(&jobs))?;
    let employer = schema.add_node(section("Employer"), after_in(&jobs, &advice))?;
    let address = schema.add_node(field_set("Address"), first_in(&employer))?;
    schema.add_node(text("City"), first_in(&address))?;
    schema.add_node(choice("Status", vec![new_option("Single")]), after(&identity))?;

    let fillable = schema.fillable_nodes();
    let places: Vec<String> = fillable
        .iter()
        .map(|fillable| {
            // Past the page, which holds them all.
            [&fillable.path[1..], &[fillable.attributes.label.as_str()]]
                .concat()
                .join("/")
        })
        .collect();

    // A repetition comes ahead of what it repeats; sections, field sets and notices only show in the paths.
    assert_eq!(
        places,
        [
            "Identity/Name",
            "Identity/Age",
            "Identity/Jobs",
            "Identity/Jobs/Employer/Address/City",
            "Status"
        ]
    );
    assert_eq!(
        fillable.iter().map(|fillable| fillable.repetition).collect::<Vec<_>>(),
        [None, None, None, Some(&jobs), None]
    );
    assert_eq!(fillable[0].id, &name);

    Ok(())
}
