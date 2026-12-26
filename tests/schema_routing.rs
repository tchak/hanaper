use app::models::Schema;
use app::models::schema::condition::RuleIssue;
use app::models::schema::{
    Audience, Children, ChoiceOption, ChoiceOptions, Condition, NodeAttributes, NodeId, NodeKind, OptionId, Position,
    RouteIssue, Unit,
};
use laravel::time::civil::{self, date};
use serde_json::{Value, json};

use crate::support;

use support::{after, blank, first};

fn now() -> civil::DateTime {
    date(2026, 5, 10).at(14, 30, 0, 0)
}

fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.into(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn number(unit: Option<Unit>) -> NodeKind {
    NodeKind::Integer {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit,
    }
}

fn choice(options: &[(&str, &str)]) -> NodeKind {
    let items = options.iter().map(|(id, label)| ChoiceOption {
        id: OptionId::from((*id).to_owned()),
        label: (*label).into(),
        value: None,
    });

    NodeKind::Choice {
        required: false,
        options: ChoiceOptions::Inline { items: items.collect() },
    }
}

fn condition(written: Value) -> Condition {
    Condition::parse(&written).unwrap()
}

/// A form that asks for an age, then for a salary to those who are 18 and over.
struct Form {
    schema: Schema,
    age: NodeId,
    salary: NodeId,
}

fn form() -> Form {
    let mut schema = blank();
    let age = schema.add_node(field("Age", number(None)), first()).unwrap();
    let salary = schema
        .add_node(
            NodeAttributes {
                condition: Some(condition(json!([">=", format!("node:{age}"), 18]))),
                ..field("Salary", number(None))
            },
            after(&age),
        )
        .unwrap();

    Form { schema, age, salary }
}

#[laravel::test]
fn applications_are_routed_by_the_fields_that_are_asked_once_of_everyone_and_compared() {
    let Form {
        mut schema,
        age,
        salary,
    } = form();
    let text = schema
        .add_node(
            field(
                "Name",
                NodeKind::Text {
                    required: false,
                    max_length: None,
                },
            ),
            after(&salary),
        )
        .unwrap();
    let assessment = schema
        .add_node(
            NodeAttributes {
                audience: Audience::Reviewers,
                ..field("Score", number(None))
            },
            after(&text),
        )
        .unwrap();
    let children = schema
        .add_node(field("Children", NodeKind::Repetition), after(&assessment))
        .unwrap();
    schema
        .add_node(
            field("Age of the child", number(None)),
            Position {
                parent: Some(children.clone()),
                after: None,
            },
        )
        .unwrap();
    let member = schema
        .add_node(field("Member", NodeKind::Boolean { required: false }), after(&children))
        .unwrap();

    let scope = schema.routing_scope();
    let sources: Vec<_> = scope.sources().iter().map(|node| node.id.clone()).collect();

    assert_eq!(sources, [age, salary, member]);
}

#[laravel::test]
fn conditions_that_the_same_answers_meet_overlap() {
    let Form { schema, age, salary } = form();
    let (age, salary) = (format!("node:{age}"), format!("node:{salary}"));

    let overlaps = |routes: &[Value]| {
        let routes: Vec<_> = routes.iter().cloned().map(condition).collect();
        let routing = schema.routing(&routes, now());
        assert!(routing.issues.iter().all(Option::is_none), "{:?}", routing.issues);

        routing.overlaps
    };

    assert_eq!(overlaps(&[json!(["<", age, 18]), json!([">=", age, 18])]), []);
    assert_eq!(overlaps(&[json!(["<=", age, 18]), json!([">=", age, 18])]), [(0, 1)]);
    // Fields that don't depend on each other are free to meet both.
    assert_eq!(
        overlaps(&[json!([">", age, 60]), json!(["<", salary, 1000]), json!(["<", age, 60])]),
        [(0, 1), (1, 2)]
    );
    // Only those who are 18 and over are asked for their salary.
    assert_eq!(overlaps(&[json!(["<", age, 18]), json!([">", salary, 1000])]), []);
    // A single branch of an `or` is enough.
    assert_eq!(
        overlaps(&[json!(["<", age, 18]), json!(["or", ["=", age, 40], ["=", age, 12]])]),
        [(0, 1)]
    );
}

#[laravel::test]
fn so_many_conditions_that_comparing_them_all_takes_long_are_not_all_compared() {
    let Form { schema, age, .. } = form();
    // Ages that no two of the conditions share, which takes every pair of their rules to tell.
    let routes: Vec<_> = (0..200)
        .map(|team| {
            let ages = (0..20).map(|rule| json!(["=", format!("node:{age}"), 18 + team * 20 + rule]));

            condition(std::iter::once(json!("or")).chain(ages).collect())
        })
        .collect();

    let few = schema.routing(&routes[..10], now());
    assert!(!few.has_unchecked_overlaps);

    let many = schema.routing(&routes, now());
    assert!(many.has_unchecked_overlaps);
    assert_eq!(many.overlaps, []);
    assert_eq!(many.issues, vec![None; 200]);
}

#[laravel::test]
fn what_no_answers_meet_is_told_and_overlaps_with_nothing() {
    let Form { schema, age, salary } = form();
    let (age, salary) = (format!("node:{age}"), format!("node:{salary}"));
    let routes = [
        condition(json!(["and", ["<", age, 18], [">", salary, 1000]])),
        condition(json!([">", age, 0])),
        condition(json!(["=", "node:gone", 1])),
    ];
    let routing = schema.routing(&routes, now());

    let Some(RouteIssue::NeverMet { contradictions }) = &routing.issues[0] else {
        panic!("{:?}", routing.issues[0]);
    };
    // The rule on the salary is at odds through what shows the salary.
    assert_eq!(contradictions[0].rules, [vec![0]]);
    assert_eq!(contradictions[0].others[0].needed_by, Some(vec![1]));

    assert_eq!(routing.issues[1], None);
    assert!(matches!(
        &routing.issues[2],
        Some(RouteIssue::Broken { issues }) if issues[0].issue == RuleIssue::SourceOutOfScope
    ));
    assert_eq!(routing.overlaps, []);
}

#[laravel::test]
fn a_rule_that_none_meet_among_others_is_told_by_its_place() {
    let mut schema = blank();
    let age = schema
        .add_node(
            field(
                "Age",
                NodeKind::Integer {
                    required: false,
                    positive: true,
                    min: None,
                    max: None,
                    unit: None,
                },
            ),
            first(),
        )
        .unwrap();
    let route = condition(json!([
        "or",
        [">", format!("node:{age}"), 60],
        ["<", format!("node:{age}"), 0]
    ]));

    let routing = schema.routing(&[route], now());

    let Some(RouteIssue::RulesNeverMet { rules }) = &routing.issues[0] else {
        panic!("{:?}", routing.issues[0]);
    };
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].place, [1]);
}

#[laravel::test]
fn a_condition_follows_the_units_and_the_options_of_the_form_but_keeps_what_it_lost() {
    let mut before = blank();
    let distance = before
        .add_node(field("Distance", number(Some(Unit::Kilometre))), first())
        .unwrap();
    let country = before
        .add_node(
            field("Country", choice(&[("", "France"), ("", "Belgium"), ("", "Spain")])),
            after(&distance),
        )
        .unwrap();
    let (of_distance, of_country) = (format!("node:{distance}"), format!("node:{country}"));

    let options = before
        .node(&country)
        .unwrap()
        .attributes
        .kind
        .inline_options()
        .unwrap()
        .to_vec();
    let (kept, lost) = (options[0].id.as_str(), options[1].id.as_str());

    let mut after_change = before.clone();
    after_change
        .update_node(&distance, field("Distance", number(Some(Unit::Metre))), None)
        .unwrap();
    after_change
        .update_node(&country, field("Country", choice(&[(kept, "France")])), None)
        .unwrap();

    let mut route = condition(json!([
        "and",
        [">", of_distance, 2],
        ["in", of_country, kept, lost],
        ["=", of_country, lost]
    ]));
    after_change.settle_route(&mut route, &before);

    assert_eq!(
        serde_json::to_value(&route).unwrap(),
        json!([
            "and",
            [">", of_distance, 2000],
            ["in", of_country, kept],
            ["=", of_country]
        ])
    );

    let mut removed = after_change.clone();
    removed.remove_node(&distance, Children::Remove).unwrap();
    let mut route = condition(json!([">", of_distance, 2000]));
    removed.settle_route(&mut route, &after_change);

    assert_eq!(route, condition(json!([">", of_distance, 2000])));
}
