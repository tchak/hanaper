use app::models::Schema;
use app::models::schema::{
    AggregateSchema, Audience, Children, NodeAttributes, NodeId, NodeKind, Position, SchemaError,
};

fn labelled(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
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

fn first() -> Position {
    Position::default()
}

fn first_in(parent: &NodeId) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: None,
    }
}

fn after(sibling: &NodeId) -> Position {
    Position {
        parent: None,
        after: Some(sibling.clone()),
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
    let mut schema = Schema::default();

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
                node.fillable.path.as_slice(),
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
    let mut first_schema = Schema::default();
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
    let mut published = Schema::default();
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
