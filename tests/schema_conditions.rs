use std::collections::HashMap;
use std::iter;

use app::models::Schema;
use app::models::schema::condition::{
    Column, Condition, Constant, Malformed, Operator, ParseError, Rule, RuleIssue, Value, ValueType,
};
use app::models::schema::{
    Audience, ChoiceOption, ChoiceOptions, NodeAttributes, NodeId, NodeKind, NodeType, OptionId, Position, SchemaError,
};
use serde::Deserialize;
use serde_json::{Value as Json, json};

/// What conditions are held to, here and wherever else they are read, checked or evaluated.
#[derive(Deserialize)]
struct Vectors {
    schema: Schema,
    scope: Vec<ScopeVector>,
    parse: Vec<ParseVector>,
    check: Vec<CheckVector>,
    evaluate: Vec<EvaluateVector>,
}

#[derive(Deserialize)]
struct ScopeVector {
    name: String,
    target: NodeId,
    sources: Vec<NodeId>,
}

#[derive(Deserialize)]
struct ParseVector {
    name: String,
    written: Json,
    /// What the condition is written back as, when not as it was written.
    canonical: Option<Json>,
    error: Option<Json>,
}

#[derive(Deserialize)]
struct CheckVector {
    name: String,
    target: NodeId,
    condition: Condition,
    issues: Json,
}

#[derive(Deserialize)]
struct EvaluateVector {
    name: String,
    target: NodeId,
    condition: Condition,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    /// The answers by the ids of their nodes, each written the way the type of its node is.
    values: HashMap<NodeId, Json>,
    holds: bool,
}

fn vectors() -> Vectors {
    serde_json::from_str(include_str!("fixtures/conditions.json")).expect("the vectors are well written")
}

/// The answer to a node of the type that the vectors write this way.
fn answer(node_type: NodeType, written: &Json) -> Option<Value> {
    Some(match node_type {
        NodeType::Text | NodeType::TextLong => Value::Text(written.as_str()?.to_owned()),
        NodeType::Integer | NodeType::Float => Value::Number(written.as_f64()?),
        NodeType::Boolean => Value::Boolean(written.as_bool()?),
        NodeType::Choice => Value::Choice(serde_json::from_value(written.clone()).ok()?),
        NodeType::ChoiceList => Value::Choices(serde_json::from_value(written.clone()).ok()?),
        NodeType::Date => Value::Date(written.as_str()?.parse().ok()?),
        NodeType::DateTime => Value::DateTime(written.as_str()?.parse().ok()?),
        NodeType::Section | NodeType::Repetition | NodeType::Notice => return None,
    })
}

fn parsed(written: Json) -> Condition {
    Condition::parse(&written).expect("the condition is well written")
}

fn rule(operator: Operator, source: &NodeId, values: Vec<Constant>) -> Condition {
    Condition::Rule(Rule {
        operator: Some(operator),
        source: Some(Column::Node(source.clone())),
        values,
    })
}

fn field(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        kind,
    }
}

fn integer(label: &str) -> NodeAttributes {
    let kind = NodeKind::Integer {
        required: false,
        min: None,
        max: None,
        unit: None,
    };

    field(label, kind)
}

fn text(label: &str) -> NodeAttributes {
    let kind = NodeKind::Text {
        required: false,
        max_length: None,
    };

    field(label, kind)
}

/// A field of the type, with one option when it is a choice.
fn of_type(node_type: NodeType) -> NodeKind {
    let required = false;
    let options = ChoiceOptions::Inline {
        items: vec![ChoiceOption {
            id: OptionId::default(),
            label: "Option".to_owned(),
            value: None,
        }],
    };

    match node_type {
        NodeType::Section => NodeKind::Section,
        NodeType::Repetition => NodeKind::Repetition,
        NodeType::Notice => NodeKind::Notice {
            level: Default::default(),
        },
        NodeType::Text => NodeKind::Text {
            required,
            max_length: None,
        },
        NodeType::TextLong => NodeKind::TextLong {
            required,
            max_length: None,
        },
        NodeType::Integer => NodeKind::Integer {
            required,
            min: None,
            max: None,
            unit: None,
        },
        NodeType::Float => NodeKind::Float {
            required,
            min: None,
            max: None,
            unit: None,
        },
        NodeType::Date => NodeKind::Date {
            required,
            past: false,
            min: None,
            max: None,
        },
        NodeType::DateTime => NodeKind::DateTime {
            required,
            past: false,
            min: None,
            max: None,
        },
        NodeType::Boolean => NodeKind::Boolean { required },
        NodeType::Choice => NodeKind::Choice { required, options },
        NodeType::ChoiceList => NodeKind::ChoiceList { required, options },
    }
}

fn after(sibling: &NodeId) -> Position {
    Position {
        parent: None,
        after: Some(sibling.clone()),
    }
}

fn issues_of(condition: &Condition, schema: &Schema, target: &NodeId) -> Result<Vec<RuleIssue>, SchemaError> {
    let issues = condition
        .check(&schema.condition_scope(target)?)
        .err()
        .unwrap_or_default();

    Ok(issues.into_iter().map(|issue| issue.issue).collect())
}

#[test]
fn a_condition_may_refer_to_the_fields_ahead_of_its_node() -> Result<(), SchemaError> {
    let vectors = vectors();

    for vector in &vectors.scope {
        let scope = vectors.schema.condition_scope(&vector.target)?;
        let sources: Vec<&NodeId> = scope.sources().iter().map(|source| &source.id).collect();

        assert_eq!(sources, vector.sources.iter().collect::<Vec<_>>(), "{}", vector.name);
    }

    Ok(())
}

#[test]
fn a_condition_is_read_from_lists_and_written_back_as_them() {
    for vector in vectors().parse {
        let outcome = match Condition::parse(&vector.written) {
            Ok(condition) => json!({ "canonical": condition }),
            Err(error) => json!({ "error": error }),
        };
        let expected = match vector.error {
            Some(error) => json!({ "error": error }),
            None => json!({ "canonical": vector.canonical.unwrap_or(vector.written) }),
        };

        assert_eq!(outcome, expected, "{}", vector.name);
    }
}

#[test]
fn a_condition_is_checked_against_what_its_node_may_refer_to() -> Result<(), SchemaError> {
    let vectors = vectors();

    for vector in &vectors.check {
        let scope = vectors.schema.condition_scope(&vector.target)?;
        let issues = vector.condition.check(&scope).err().unwrap_or_default();

        assert_eq!(json!(issues), vector.issues, "{}", vector.name);
    }

    Ok(())
}

#[test]
fn a_condition_holds_of_the_answers_or_not() -> Result<(), SchemaError> {
    let vectors = vectors();
    let types = vectors.schema.node_types();

    for vector in &vectors.evaluate {
        let scope = vectors.schema.condition_scope(&vector.target)?;
        let resolved = vector
            .condition
            .check(&scope)
            .unwrap_or_else(|issues| panic!("{}: {issues:?}", vector.name));

        for case in &vector.cases {
            let values: HashMap<NodeId, Value> = case
                .values
                .iter()
                .map(|(id, written)| {
                    let value = types.get(id).and_then(|node_type| answer(*node_type, written));

                    (
                        id.clone(),
                        value.unwrap_or_else(|| panic!("{}: `{id}` can't be {written}", vector.name)),
                    )
                })
                .collect();

            assert_eq!(
                resolved.holds(&values),
                case.holds,
                "{} with {:?}",
                vector.name,
                case.values
            );
        }
    }

    Ok(())
}

#[test]
fn a_condition_keeps_to_its_limits() {
    let group = |rules: usize| {
        let rules = iter::repeat_n(json!(["blank?", "node:jqbms"]), rules);

        Json::Array(iter::once(json!("and")).chain(rules).collect())
    };
    let one_of = |options: usize| {
        let options = iter::repeat_n(json!("z2574"), options);

        Json::Array([json!("in"), json!("node:jqbms")].into_iter().chain(options).collect())
    };
    let equal_to = |length: usize| json!(["=", "node:jqbms", "é".repeat(length)]);
    let refused = |path: &[usize], reason| {
        Err(ParseError {
            path: path.to_vec(),
            reason,
        })
    };

    assert!(Condition::parse(&group(Condition::MAX_RULES)).is_ok());
    assert_eq!(
        Condition::parse(&group(Condition::MAX_RULES + 1)),
        refused(&[Condition::MAX_RULES + 1], Malformed::TooManyRules)
    );

    assert!(Condition::parse(&one_of(Condition::MAX_VALUES)).is_ok());
    assert_eq!(
        Condition::parse(&one_of(Condition::MAX_VALUES + 1)),
        refused(&[], Malformed::TooManyValues)
    );

    assert!(Condition::parse(&equal_to(Condition::MAX_VALUE_LENGTH)).is_ok());
    assert_eq!(
        Condition::parse(&equal_to(Condition::MAX_VALUE_LENGTH + 1)),
        refused(&[2], Malformed::ValueTooLong)
    );
}

#[test]
fn a_condition_is_serialized_as_it_is_written() {
    let written = r#"["or",[">=","node:jqbms",18],["in","node:z2574","qdzvh","b3k9m"],[null,null]]"#;

    let condition: Condition = serde_json::from_str(written).expect("the condition is well written");

    assert_eq!(
        serde_json::to_string(&condition).expect("a condition is written"),
        written
    );
}

#[test]
fn what_is_not_a_condition_is_told_with_where_it_goes_wrong() {
    let whole = serde_json::from_str::<Condition>(r#"{"and":[]}"#).expect_err("an object is no condition");
    let within = serde_json::from_str::<Condition>(r#"["or",["~","node:jqbms",1]]"#).expect_err("`~` is no operator");

    assert_eq!(whole.to_string(), "A condition is written as a list.");
    assert!(
        within
            .to_string()
            .starts_with("An operator is written as one of `=`, `!=`,")
    );
    assert!(
        within
            .to_string()
            .ends_with("or as `null` until it is chosen. See `/1/0`.")
    );
}

#[test]
fn a_rule_only_lacks_something_or_holds_what_the_schema_refuses() {
    let lacking = [RuleIssue::NoSource, RuleIssue::NoOperator, RuleIssue::NoValue];
    let refused = [
        RuleIssue::SourceOutOfScope,
        RuleIssue::OperatorNotApplicable,
        RuleIssue::ValueMismatch,
        RuleIssue::UnknownOption {
            option: "z2574".to_owned(),
        },
    ];

    assert!(lacking.iter().all(RuleIssue::is_hole));
    assert!(!refused.iter().any(RuleIssue::is_hole));
}

#[test]
fn a_condition_follows_its_node_and_its_sources_around_the_schema() -> Result<(), SchemaError> {
    let mut schema = Schema::default();
    let age = schema.add_node(integer("Age"), Position::default())?;
    let notes = schema.add_node(text("Notes"), after(&age))?;
    let adult = rule(Operator::GtEq, &age, vec![Constant::Number(18.0)]);

    assert_eq!(issues_of(&adult, &schema, &notes)?, []);

    schema.move_node(&notes, Position::default())?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, [RuleIssue::SourceOutOfScope]);

    schema.move_node(&notes, after(&age))?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, []);

    let for_reviewers = |attributes: NodeAttributes| NodeAttributes {
        audience: Audience::Reviewers,
        ..attributes
    };

    schema.update_node(&age, for_reviewers(integer("Age")), None)?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, [RuleIssue::SourceOutOfScope]);

    schema.update_node(&notes, for_reviewers(text("Notes")), None)?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, []);

    Ok(())
}

#[test]
fn a_condition_on_a_node_the_schema_does_not_have_has_no_scope() -> Result<(), SchemaError> {
    let mut schema = Schema::default();
    let age = schema.add_node(integer("Age"), Position::default())?;
    let gone = NodeId::from("b3k9m".to_owned());

    assert!(schema.condition_scope(&age).is_ok());
    assert_eq!(
        schema.condition_scope(&gone).err(),
        Some(SchemaError::NodeNotFound(gone))
    );

    Ok(())
}

#[test]
fn a_type_takes_the_operators_it_offers_and_no_other() -> Result<(), SchemaError> {
    let fields = [
        NodeType::Text,
        NodeType::TextLong,
        NodeType::Integer,
        NodeType::Float,
        NodeType::Date,
        NodeType::DateTime,
        NodeType::Boolean,
        NodeType::Choice,
        NodeType::ChoiceList,
    ];

    for node_type in fields {
        let mut schema = Schema::default();
        let source = schema.add_node(field("Source", of_type(node_type)), Position::default())?;
        let target = schema.add_node(text("Target"), after(&source))?;

        let kind = &schema.node(&source).expect("the source was added").attributes.kind;
        let option = kind.inline_options().map(|options| options[0].id.to_string());
        let value_type = node_type.value_type().expect("a field has answers");
        let value = match value_type {
            ValueType::Text => Constant::Text("Ada".to_owned()),
            ValueType::Number => Constant::Number(18.0),
            ValueType::Boolean => Constant::Boolean(true),
            ValueType::Choice | ValueType::Choices => Constant::Text(option.expect("a choice has options")),
            ValueType::Date => Constant::Text("2024-05-10".to_owned()),
            ValueType::DateTime => Constant::Text("2024-05-10T14:30".to_owned()),
        };

        for operator in Operator::ALL {
            let values = iter::repeat_n(value.clone(), *operator.values().start()).collect();
            let issues = issues_of(&rule(operator, &source, values), &schema, &target)?;
            let expected: &[RuleIssue] = match value_type.operators().contains(&operator) {
                true => &[],
                false => &[RuleIssue::OperatorNotApplicable],
            };

            assert_eq!(issues, expected, "`{operator}` on {node_type:?}");
        }
    }

    Ok(())
}

#[test]
fn only_a_field_has_answers_for_a_condition() {
    let none = [NodeType::Section, NodeType::Repetition, NodeType::Notice];

    assert!(none.iter().all(|node_type| node_type.value_type().is_none()));
}

#[test]
fn an_answer_of_another_type_is_there_and_nothing_more() -> Result<(), SchemaError> {
    let mut schema = Schema::default();
    let age = schema.add_node(integer("Age"), Position::default())?;
    let notes = schema.add_node(text("Notes"), after(&age))?;
    let scope = schema.condition_scope(&notes)?;

    // An answer given when the node was a text, which it no longer is.
    let values = HashMap::from([(age.clone(), Value::Text("18".to_owned()))]);
    let holds = |operator, values_of_rule| {
        let resolved = rule(operator, &age, values_of_rule).check(&scope);

        resolved.map(|resolved| resolved.holds(&values))
    };

    assert_eq!(holds(Operator::Eq, vec![Constant::Number(18.0)]), Ok(false));
    assert_eq!(holds(Operator::NotEq, vec![Constant::Number(18.0)]), Ok(false));
    assert_eq!(holds(Operator::Present, vec![]), Ok(true));
    assert_eq!(holds(Operator::Blank, vec![]), Ok(false));

    Ok(())
}

#[test]
fn the_options_of_a_list_of_its_own_are_taken_as_they_are_written() -> Result<(), SchemaError> {
    let schema: Schema = serde_json::from_value(json!({
        "version": 1,
        "next_id": 2,
        "nodes": [
            {
                "id": "jqbms",
                "type": "choice",
                "label": "Town",
                "required": false,
                "options": { "source": "list", "list_id": "0193a5b8-7c1e-7d3a-9f4b-2a6c8e0d1f35" },
            },
            { "id": "z2574", "type": "text", "label": "Notes", "required": false, "max_length": null },
        ],
    }))
    .expect("the schema is well written");
    let notes = NodeId::from("z2574".to_owned());

    let condition = parsed(json!(["in", "node:jqbms", "lyon", "nantes"]));
    let mistaken = parsed(json!(["=", "node:jqbms", 69]));

    assert_eq!(issues_of(&condition, &schema, &notes)?, []);
    assert_eq!(issues_of(&mistaken, &schema, &notes)?, [RuleIssue::ValueMismatch]);

    Ok(())
}
