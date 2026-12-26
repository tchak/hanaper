use app::models::Schema;
use app::models::schema::condition::{Condition, OtherRule};
use app::models::schema::{
    AggregateSchema, Audience, Change, Children, Node, NodeAttributes, NodeId, NodeKind, Position, SchemaError,
    SchemaIssue,
};
use laravel::time::civil::{self, date};
use serde_json::{Value as Json, json};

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

fn page(label: &str) -> NodeAttributes {
    labelled(label, NodeKind::Page)
}

fn section(label: &str) -> NodeAttributes {
    labelled(label, NodeKind::Section)
}

fn integer(label: &str) -> NodeAttributes {
    labelled(
        label,
        NodeKind::Integer {
            required: false,
            positive: false,
            min: None,
            max: None,
            unit: None,
        },
    )
}

/// The node, only shown when the rule on the field holds: `[">=", 18]`.
fn shown_when(attributes: NodeAttributes, field: &NodeId, rule: Json) -> NodeAttributes {
    let condition = json!([rule[0], format!("node:{field}"), rule[1]]);

    NodeAttributes {
        condition: Some(Condition::parse(&condition).expect("the condition is well written")),
        ..attributes
    }
}

fn first() -> Position {
    Position::default()
}

fn after(sibling: &NodeId) -> Position {
    Position {
        parent: None,
        after: Some(sibling.clone()),
    }
}

fn first_in(parent: &NodeId) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: None,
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

fn condition_of<'a>(schema: &'a Schema, id: &NodeId) -> Option<&'a Condition> {
    schema.node(id).expect("the node exists").attributes.condition.as_ref()
}

struct Form {
    schema: Schema,
    household: NodeId,
    age: NodeId,
    work: NodeId,
    salary: NodeId,
    review: NodeId,
}

/// The schema `Household[Age] Work[Salary] Review[Score]`, whose second page is only shown from
/// an age of 18.
fn form() -> Result<Form, SchemaError> {
    let mut schema = Schema::default();

    let household = schema.add_node(page("Household"), first())?;
    let age = schema.add_node(integer("Age"), first_in(&household))?;
    let work = schema.add_node(shown_when(page("Work"), &age, json!([">=", 18])), after(&household))?;
    let salary = schema.add_node(integer("Salary"), first_in(&work))?;
    let review = schema.add_node(page("Review"), after(&work))?;
    schema.add_node(integer("Score"), first_in(&review))?;

    Ok(Form {
        schema,
        household,
        age,
        work,
        salary,
        review,
    })
}

#[test]
fn a_page_is_only_at_the_top_of_a_schema() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        household,
        work,
        ..
    } = form()?;
    let identity = schema.add_node(section("Identity"), first_in(&household))?;

    for parent in [&household, &identity] {
        assert_eq!(
            schema.add_node(page("Address"), first_in(parent)),
            Err(SchemaError::NestedPage)
        );
        assert_eq!(schema.move_node(&work, first_in(parent)), Err(SchemaError::NestedPage));
    }

    Ok(())
}

#[test]
fn everything_else_is_on_a_page() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        household,
        age,
        ..
    } = form()?;

    assert_eq!(
        schema.add_node(integer("Height"), first()),
        Err(SchemaError::OutsidePage)
    );
    assert_eq!(
        schema.add_node(section("Identity"), after(&household)),
        Err(SchemaError::OutsidePage)
    );
    assert_eq!(schema.move_node(&age, first()), Err(SchemaError::OutsidePage));

    Ok(())
}

#[test]
fn sections_nest_as_deep_in_any_page() -> Result<(), SchemaError> {
    let Form {
        mut schema, household, ..
    } = form()?;
    let mut parent = household;

    for _ in 0..Schema::MAX_SECTION_DEPTH {
        parent = schema.add_node(section("Section"), first_in(&parent))?;
    }

    assert_eq!(
        schema.add_node(section("Too deep"), first_in(&parent)),
        Err(SchemaError::TooDeep)
    );

    Ok(())
}

#[test]
fn a_page_is_for_everyone() -> Result<(), SchemaError> {
    let Form { mut schema, review, .. } = form()?;
    let for_reviewers = NodeAttributes {
        audience: Audience::Reviewers,
        ..page("Review")
    };

    assert_eq!(
        schema.update_node(&review, for_reviewers.clone(), None),
        Err(SchemaError::PageForReviewers)
    );
    assert_eq!(
        schema.add_node(for_reviewers, first()),
        Err(SchemaError::PageForReviewers)
    );

    Ok(())
}

#[test]
fn a_page_depends_on_the_pages_ahead_of_it() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        household,
        age,
        work,
        salary,
        ..
    } = form()?;

    assert!(condition_of(&schema, &work).is_some());

    // Neither on what it holds itself, nor on anything when it is the first.
    for (id, label, source) in [(&work, "Work", &salary), (&household, "Household", &age)] {
        let attributes = shown_when(page(label), source, json!([">", 0]));

        assert!(matches!(
            schema.update_node(id, attributes, None),
            Err(SchemaError::ConditionRefused(_))
        ));
    }

    Ok(())
}

#[test]
fn the_first_page_is_always_shown() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        household,
        work,
        ..
    } = form()?;

    let before = schema.clone();
    let incomplete = schema.move_node(&work, first())?;

    assert!(incomplete.is_empty());
    assert_eq!(condition_of(&schema, &work), None);
    assert!(schema.opened_first_page(&before));

    // A condition that is still to complete is no different.
    let mut blank = page("Work");
    blank.condition = Some(Condition::parse(&json!([null, null])).expect("the condition is well written"));
    schema.update_node(&work, blank, None)?;
    assert_eq!(condition_of(&schema, &work), None);

    let before = schema.clone();
    schema.move_node(&household, first())?;
    assert!(!schema.opened_first_page(&before));

    Ok(())
}

#[test]
fn the_page_that_follows_a_removed_first_page_is_always_shown() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        household,
        work,
        ..
    } = form()?;
    let before = schema.clone();

    let (_, incomplete) = schema.remove_node(&household, Children::Remove)?;

    assert!(incomplete.is_empty());
    assert_eq!(condition_of(&schema, &work), None);
    assert!(schema.opened_first_page(&before));

    Ok(())
}

#[test]
fn what_a_removed_page_holds_can_go_to_the_page_next_to_it() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        household,
        work,
        review,
        ..
    } = form()?;

    assert_eq!(
        schema.remove_node(&work, Children::Restrict),
        Err(SchemaError::NotEmpty)
    );

    schema.remove_node(&work, Children::Lift)?;
    assert_eq!(outline(schema.nodes()), "Household[Age Salary] Review[Score]");

    schema.remove_node(&household, Children::Lift)?;
    assert_eq!(outline(schema.nodes()), "Review[Age Salary Score]");

    assert_eq!(
        schema.remove_node(&review, Children::Lift),
        Err(SchemaError::NoOtherPage)
    );

    Ok(())
}

#[test]
fn a_page_that_holds_nothing_is_told() -> Result<(), SchemaError> {
    let Form { mut schema, review, .. } = form()?;
    let contact = schema.add_node(page("Contact"), after(&review))?;

    assert_eq!(
        schema.issues(now()),
        [SchemaIssue::EmptyContainer {
            id: contact,
            label: "Contact".to_owned()
        }]
    );

    Ok(())
}

#[test]
fn what_a_page_holds_is_held_to_the_condition_of_the_page() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        age,
        work,
        salary,
        ..
    } = form()?;
    schema.update_node(&salary, shown_when(integer("Salary"), &age, json!(["<", 10])), None)?;

    let found = schema.never_holding(now());

    let [never_holds] = found.as_slice() else {
        panic!("expected a single condition that never holds, got {found:?}");
    };
    assert_eq!(never_holds.node, salary);
    assert_eq!(
        never_holds.contradictions[0].others,
        [OtherRule {
            node: work,
            place: Vec::new(),
            needed_by: None
        }]
    );

    Ok(())
}

#[test]
fn a_page_is_held_to_the_condition_of_the_page_of_its_source() -> Result<(), SchemaError> {
    let Form {
        mut schema,
        age,
        work,
        salary,
        review,
        ..
    } = form()?;
    let of_minors = schema.add_node(shown_when(page("School"), &age, json!(["<", 18])), after(&review))?;
    schema.add_node(integer("Grade"), first_in(&of_minors))?;

    assert!(schema.never_holding(now()).is_empty());

    // It takes a salary, which is only asked from an age of 18.
    let condition = json!([
        "and",
        ["<", format!("node:{age}"), 18],
        [">", format!("node:{salary}"), 0]
    ]);
    let mut attributes = page("School");
    attributes.condition = Some(Condition::parse(&condition).expect("the condition is well written"));
    schema.update_node(&of_minors, attributes, None)?;

    let found = schema.never_holding(now());

    let [never_holds] = found.as_slice() else {
        panic!("expected a single condition that never holds, got {found:?}");
    };
    assert_eq!(never_holds.node, of_minors);
    assert_eq!(
        never_holds.contradictions[0].others,
        [OtherRule {
            node: work,
            place: Vec::new(),
            needed_by: Some(vec![1])
        }]
    );

    Ok(())
}

#[test]
fn pages_are_followed_from_a_schema_to_the_next() -> Result<(), SchemaError> {
    let Form {
        schema: published,
        work,
        review,
        ..
    } = form()?;
    let mut draft = published.clone();
    draft.move_node(&review, first())?;

    let diff = published.diff(&draft);
    let [change] = diff.changes() else {
        panic!("expected a single change, got {diff:?}");
    };
    assert_eq!(change.id, review);
    assert!(matches!(change.change, Change::Changed { moved: true, .. }));

    draft.remove_node(&work, Children::Remove)?;

    let aggregate = AggregateSchema::of([&published, &draft]);
    let places: Vec<String> = aggregate
        .fillable_nodes()
        .iter()
        .map(|node| format!("{}/{}", node.fillable.path.join("/"), node.fillable.attributes.label))
        .collect();
    assert_eq!(places, ["Review/Score", "Household/Age", "Work/Salary"]);

    Ok(())
}
