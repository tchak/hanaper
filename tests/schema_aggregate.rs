use std::collections::HashSet;

use app::models::Schema;
use app::models::schema::{
    AggregateSchema, Audience, Children, Condition, NodeAttributes, NodeId, NodeKind, Position, SchemaError, Unit,
};
use serde_json::json;

use crate::support;

use support::{after, blank, first};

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

fn repetition(label: &str) -> NodeAttributes {
    labelled(label, NodeKind::Repetition)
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

/// The schema `Identity[Name Age] Notes`, and the ids of its nodes in that order.
fn form() -> Result<(Schema, [NodeId; 4]), SchemaError> {
    let mut schema = blank();

    let identity = schema.add_node(section("Identity"), first())?;
    let name = schema.add_node(text("Name"), first_in(&identity))?;
    let age = schema.add_node(text("Age"), after_in(&identity, &name))?;
    let notes = schema.add_node(text("Notes"), after(&identity))?;

    Ok((schema, [identity, name, age, notes]))
}

/// What the schemas ask or asked to be filled in, in the order of their aggregate, each as
/// where it is: `Identity/Name`, or `Identity/Name (removed)` once the latest no longer has it.
fn outline<'a>(schemas: impl IntoIterator<Item = &'a Schema>) -> Vec<String> {
    AggregateSchema::of(schemas)
        .fillable_nodes()
        .iter()
        .map(|node| {
            let place = [
                // Past the page, which holds them all.
                &node.fillable.path[1..],
                &[node.fillable.attributes.label.as_str()],
            ]
            .concat()
            .join("/");

            match node.removed {
                true => format!("{place} (removed)"),
                false => place,
            }
        })
        .collect()
}

#[test]
fn the_aggregate_of_a_schema_is_the_schema() -> Result<(), SchemaError> {
    let (schema, _) = form()?;

    assert_eq!(outline([&schema]), ["Identity/Name", "Identity/Age", "Notes"]);
    assert_eq!(outline([&schema, &schema]), ["Identity/Name", "Identity/Age", "Notes"]);
    assert!(outline([]).is_empty());

    Ok(())
}

#[test]
fn a_removed_node_stays_after_the_node_it_followed() -> Result<(), SchemaError> {
    let mut first_schema = blank();
    let street = first_schema.add_node(text("Street"), first())?;
    let city = first_schema.add_node(text("City"), after(&street))?;
    let country = first_schema.add_node(text("Country"), after(&city))?;
    let phone = first_schema.add_node(text("Phone"), after(&country))?;

    let mut second = first_schema.clone();
    second.remove_node(&city, Children::Restrict)?;
    second.remove_node(&country, Children::Restrict)?;
    second.add_node(text("Email"), after(&street))?;

    assert_eq!(
        outline([&first_schema, &second]),
        ["Street", "City (removed)", "Country (removed)", "Email", "Phone"]
    );

    // With no node left that it followed, it comes first.
    let mut third = second.clone();
    third.remove_node(&street, Children::Restrict)?;
    third.move_node(&phone, first())?;

    assert_eq!(
        outline([&first_schema, &second, &third]),
        [
            "Street (removed)",
            "City (removed)",
            "Country (removed)",
            "Phone",
            "Email"
        ]
    );

    Ok(())
}

#[test]
fn a_removed_node_follows_the_node_that_held_it() -> Result<(), SchemaError> {
    let (published, [identity, _, age, notes]) = form()?;

    let mut latest = published.clone();
    latest.remove_node(&age, Children::Restrict)?;
    latest.move_node(&identity, after(&notes))?;

    assert_eq!(
        outline([&published, &latest]),
        ["Notes", "Identity/Name", "Identity/Age (removed)"]
    );

    Ok(())
}

#[test]
fn a_removed_section_keeps_what_was_removed_with_it() -> Result<(), SchemaError> {
    let (published, [identity, ..]) = form()?;

    let mut emptied = published.clone();
    emptied.remove_node(&identity, Children::Remove)?;

    assert_eq!(
        outline([&published, &emptied]),
        ["Identity/Name (removed)", "Identity/Age (removed)", "Notes"]
    );

    // What left it for its parent is still asked for, there and nowhere else.
    let mut lifted = published.clone();
    lifted.remove_node(&identity, Children::Lift)?;

    assert_eq!(outline([&published, &lifted]), ["Name", "Age", "Notes"]);

    Ok(())
}

#[test]
fn a_removed_repetition_keeps_what_it_repeated() -> Result<(), SchemaError> {
    let mut published = blank();
    let jobs = published.add_node(repetition("Jobs"), first())?;
    published.add_node(text("Title"), first_in(&jobs))?;

    let mut latest = published.clone();
    latest.remove_node(&jobs, Children::Remove)?;
    latest.add_node(text("Notes"), first())?;

    let aggregate = AggregateSchema::of([&published, &latest]);
    let fillable = aggregate.fillable_nodes();

    assert_eq!(
        outline([&published, &latest]),
        ["Jobs (removed)", "Jobs/Title (removed)", "Notes"]
    );
    assert_eq!(fillable[1].fillable.repetition, Some(&jobs));

    Ok(())
}

#[test]
fn a_node_is_as_the_latest_schema_that_has_it() -> Result<(), SchemaError> {
    let (first_schema, [identity, name, age, notes]) = form()?;

    let mut second = first_schema.clone();
    second.update_node(&age, text("Date of birth"), None)?;

    let mut third = second.clone();
    third.remove_node(&age, Children::Restrict)?;
    third.update_node(&name, text("Full name"), None)?;
    third.update_node(&identity, section("You"), None)?;
    third.move_node(&notes, first())?;

    // A node that is gone keeps the last label it had, where the node that held it is by now.
    assert_eq!(
        outline([&first_schema, &second, &third]),
        ["Notes", "You/Full name", "You/Date of birth (removed)"]
    );

    Ok(())
}

#[test]
fn the_nodes_a_column_needs_are_those_that_tell_whether_it_is_shown() -> Result<(), SchemaError> {
    let mut schema = blank();
    let name = schema.add_node(text("Name"), first())?;
    let member = schema.add_node(text("Member"), after(&name))?;
    let details = schema.add_node(
        NodeAttributes {
            condition: Some(present(&member)),
            ..section("Details")
        },
        after(&member),
    )?;
    let number = schema.add_node(
        NodeAttributes {
            condition: Some(present(&name)),
            ..text("Number")
        },
        first_in(&details),
    )?;
    let jobs = schema.add_node(repetition("Jobs"), after(&details))?;
    let title = schema.add_node(text("Title"), first_in(&jobs))?;
    let salary = schema.add_node(
        NodeAttributes {
            condition: Some(present(&title)),
            ..text("Salary")
        },
        after_in(&jobs, &title),
    )?;
    let notes = schema.add_node(text("Notes"), after(&jobs))?;
    let aggregate = AggregateSchema::of([&schema]);

    // What holds the field, what hides it, and what hides what holds it: the page included.
    assert_eq!(
        aggregate.needed_for([&number]),
        HashSet::from([support::page(), details, member, number, name])
    );
    // The repetition holds the rows the field is answered in.
    assert_eq!(
        aggregate.needed_for([&salary]),
        HashSet::from([support::page(), jobs.clone(), title, salary])
    );
    assert_eq!(aggregate.needed_for([&notes]), HashSet::from([support::page(), notes]));
    assert_eq!(aggregate.needed_for([&jobs]), HashSet::from([support::page(), jobs]));

    Ok(())
}

#[test]
fn a_removed_node_is_shown_by_its_source_in_the_unit_it_has_by_now() -> Result<(), SchemaError> {
    let height = |unit| {
        labelled(
            "Height",
            NodeKind::Float {
                required: false,
                positive: false,
                min: None,
                max: None,
                unit: Some(unit),
            },
        )
    };
    let mut first_schema = blank();
    let source = first_schema.add_node(height(Unit::Centimetre), first())?;
    let condition = |number: f64| Condition::parse(&json!([">=", format!("node:{source}"), number])).ok();
    let notes = first_schema.add_node(
        NodeAttributes {
            condition: condition(150.0),
            ..text("Notes")
        },
        after(&source),
    )?;

    let mut latest = first_schema.clone();
    latest.update_node(&source, height(Unit::Metre), None)?;
    latest.remove_node(&notes, Children::Restrict)?;

    let aggregate = AggregateSchema::of([&first_schema, &latest]);
    let placed = aggregate.placed();
    let removed = placed.iter().find(|placed| placed.node.id == notes).expect("the notes");

    assert_eq!(removed.node.attributes.condition, condition(1.5));

    Ok(())
}

fn present(source: &NodeId) -> Condition {
    Condition::parse(&json!(["present?", format!("node:{source}")])).expect("the rule is written right")
}
