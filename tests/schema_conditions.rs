use std::collections::HashMap;
use std::iter;

use app::models::Schema;
use app::models::schema::condition::{
    Column, Condition, ConditionIssue, Constant, Malformed, Operator, ParseError, Rule, RuleIssue, Value, ValueType,
};
use app::models::schema::{
    Audience, Children, ChoiceOption, ChoiceOptions, NodeAttributes, NodeId, NodeKind, NodeType, OptionId, Position,
    SchemaError, SchemaIssue, Unit,
};
use laravel::testing::prelude::*;
use laravel::time::civil::{self, date};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::support;

use support::{after, blank, first};

/// The moment a schema is looked at for what keeps it from being published.
fn now() -> civil::DateTime {
    date(2026, 5, 10).at(14, 30, 0, 0)
}

/// What conditions are held to, here and wherever else they are read, checked or evaluated.
#[derive(Deserialize)]
struct Vectors {
    schema: Schema,
    /// The operators the answers of a field of each type take, as they are written.
    operators: HashMap<String, Vec<String>>,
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
        NodeType::Page | NodeType::Section | NodeType::Repetition | NodeType::FieldSet | NodeType::Notice => {
            return None;
        }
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
        read_only: false,
        condition: None,
        kind,
    }
}

fn integer(label: &str) -> NodeAttributes {
    let kind = NodeKind::Integer {
        required: false,
        positive: false,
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
    let options = ChoiceOptions::inline([ChoiceOption {
        id: OptionId::default(),
        label: "Option".to_owned(),
        value: None,
    }]);

    match node_type {
        NodeType::Page => NodeKind::Page,
        NodeType::Section => NodeKind::Section,
        NodeType::Repetition => NodeKind::Repetition,
        NodeType::FieldSet => NodeKind::FieldSet,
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
            positive: false,
            min: None,
            max: None,
            unit: None,
        },
        NodeType::Float => NodeKind::Float {
            required,
            positive: false,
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

fn first_in(parent: &NodeId) -> Position {
    Position {
        parent: Some(parent.clone()),
        after: None,
    }
}

fn section(label: &str) -> NodeAttributes {
    field(label, NodeKind::Section)
}

fn for_reviewers(attributes: NodeAttributes) -> NodeAttributes {
    NodeAttributes {
        audience: Audience::Reviewers,
        ..attributes
    }
}

/// A choice between options of these labels, or of these ids for those the schema gave one.
fn choice(label: &str, options: &[&str], known: &[OptionId]) -> NodeAttributes {
    let items = options.iter().map(|option| {
        let known = known.iter().find(|known| known.as_str() == *option);

        ChoiceOption {
            id: known.cloned().unwrap_or_default(),
            label: option.to_string(),
            value: None,
        }
    });
    let kind = NodeKind::Choice {
        required: false,
        options: ChoiceOptions::inline(items),
    };

    field(label, kind)
}

fn options_of(schema: &Schema, id: &NodeId) -> Vec<OptionId> {
    let kind = &schema.node(id).expect("the node exists").attributes.kind;
    let options = kind.inline_options().expect("the node lists its options");

    options.iter().map(|item| item.option.id.clone()).collect()
}

/// The node, shown when the condition written this way holds.
fn shown_when(attributes: NodeAttributes, condition: Json) -> NodeAttributes {
    NodeAttributes {
        condition: Some(parsed(condition)),
        ..attributes
    }
}

/// How a rule writes the node as its source.
fn column(id: &NodeId) -> String {
    Column::Node(id.clone()).to_string()
}

/// The condition of the node as it is written, `null` for a node that has none.
fn condition_of(schema: &Schema, id: &NodeId) -> Json {
    json!(schema.node(id).expect("the node exists").attributes.condition)
}

fn refused(rule: &[usize], issue: RuleIssue) -> SchemaError {
    SchemaError::ConditionRefused(vec![ConditionIssue {
        rule: rule.to_vec(),
        issue,
    }])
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

#[laravel::test]
async fn what_is_not_a_condition_is_told_with_where_it_goes_wrong(_app: Application) {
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
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let notes = schema.add_node(text("Notes"), after(&age))?;
    let adult = rule(Operator::GtEq, &age, vec![Constant::Number(18.0)]);

    assert_eq!(issues_of(&adult, &schema, &notes)?, []);

    schema.move_node(&notes, first())?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, [RuleIssue::SourceOutOfScope]);

    schema.move_node(&notes, after(&age))?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, []);

    schema.update_node(&age, for_reviewers(integer("Age")), None)?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, [RuleIssue::SourceOutOfScope]);

    schema.update_node(&notes, for_reviewers(text("Notes")), None)?;
    assert_eq!(issues_of(&adult, &schema, &notes)?, []);

    Ok(())
}

#[test]
fn a_condition_on_a_node_the_schema_does_not_have_has_no_scope() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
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
        let mut schema = blank();
        let source = schema.add_node(field("Source", of_type(node_type)), first())?;
        let target = schema.add_node(text("Target"), after(&source))?;

        let kind = &schema.node(&source).expect("the source was added").attributes.kind;
        let option = kind.inline_options().map(|options| options[0].option.id.to_string());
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
fn a_type_offers_the_operators_the_vectors_give_it() {
    let offered: HashMap<String, Vec<String>> = NodeType::ALL
        .into_iter()
        .filter_map(|node_type| {
            let operators = node_type.value_type()?.operators();
            let written = serde_json::to_value(node_type).ok()?.as_str()?.to_owned();

            Some((written, operators.iter().map(Operator::to_string).collect()))
        })
        .collect();

    assert_eq!(offered, vectors().operators);
}

#[test]
fn only_a_field_has_answers_for_a_condition() {
    let none = [
        NodeType::Section,
        NodeType::Repetition,
        NodeType::FieldSet,
        NodeType::Notice,
    ];

    assert!(none.iter().all(|node_type| node_type.value_type().is_none()));
}

#[test]
fn an_answer_of_another_type_is_there_and_nothing_more() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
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
fn a_date_is_compared_to_one_that_a_browser_reads() -> Result<(), SchemaError> {
    let mut schema = blank();
    let day = schema.add_node(field("Day", of_type(NodeType::Date)), first())?;
    let moment = schema.add_node(field("Moment", of_type(NodeType::DateTime)), after(&day))?;
    let notes = schema.add_node(text("Notes"), after(&moment))?;

    for (source, value, issues) in [
        (&day, "0001-01-01", vec![]),
        (&day, "0000-01-01", vec![RuleIssue::ValueMismatch]),
        (&day, "-009999-01-01", vec![RuleIssue::ValueMismatch]),
        (&moment, "9999-12-31T23:59", vec![]),
        (&moment, "-009999-01-01T00:00", vec![RuleIssue::ValueMismatch]),
    ] {
        let condition = parsed(json!(["<", column(source), value]));

        assert_eq!(issues_of(&condition, &schema, &notes)?, issues, "{value}");
    }

    Ok(())
}

#[test]
fn the_options_of_an_option_set_are_taken_as_they_are_written() -> Result<(), SchemaError> {
    let schema: Schema = serde_json::from_value(json!({
            "next_id": 2,
            "nodes": [
    { "id": "page", "type": "page", "label": "Page", "children": [
                {
                    "id": "jqbms",
                    "type": "choice",
                    "label": "Town",
                    "required": false,
                    "options": {
                        "source": "option_set",
                        "option_set_id": "0193a5b8-7c1e-7d3a-9f4b-2a6c8e0d1f35",
                        "version": 1,
                    },
                },
                { "id": "z2574", "type": "text", "label": "Notes", "required": false, "max_length": null },
            ] },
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

#[test]
fn a_node_is_given_a_condition_which_its_schema_keeps() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let adult = json!([">=", column(&age), 18]);
    let notes = schema.add_node(shown_when(text("Notes"), adult.clone()), after(&age))?;

    assert_eq!(condition_of(&schema, &notes), adult);
    assert_eq!(condition_of(&schema, &age), json!(null));

    let stored = json!(schema);

    let held = &stored["nodes"][0]["children"];
    assert_eq!(held[1]["condition"], adult);
    assert!(held[0].get("condition").is_none());
    assert_eq!(serde_json::from_value::<Schema>(stored).ok(), Some(schema.clone()));

    schema.update_node(&notes, text("Notes"), None)?;

    assert_eq!(condition_of(&schema, &notes), json!(null));

    Ok(())
}

#[test]
fn a_condition_in_the_making_is_given_to_a_node_as_it_is() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let lacking = json!([
        "or",
        [null, null],
        ["=", null, 2],
        [null, column(&age)],
        [">", column(&age)]
    ]);

    let notes = schema.add_node(shown_when(text("Notes"), lacking.clone()), after(&age))?;

    assert_eq!(condition_of(&schema, &notes), lacking);

    Ok(())
}

#[test]
fn a_condition_the_schema_refuses_is_not_given_to_a_node() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let notes = schema.add_node(text("Notes"), after(&age))?;
    let before = schema.clone();

    let on_itself = shown_when(text("Notes"), json!(["blank?", column(&notes)]));
    let included = shown_when(text("Notes"), json!(["includes", column(&age), 18]));
    let mistaken = shown_when(text("Notes"), json!(["or", [null, null], [">", column(&age), "18"]]));
    let ahead = shown_when(integer("Age"), json!(["present?", column(&notes)]));
    let unknown = shown_when(text("Closing"), json!(["blank?", "node:b3k9m"]));

    assert_eq!(
        schema.update_node(&notes, on_itself, None),
        Err(refused(&[], RuleIssue::SourceOutOfScope))
    );
    assert_eq!(
        schema.update_node(&notes, included, None),
        Err(refused(&[], RuleIssue::OperatorNotApplicable))
    );
    // What a rule only lacks is no reason to refuse it.
    assert_eq!(
        schema.update_node(&notes, mistaken, None),
        Err(refused(&[1], RuleIssue::ValueMismatch))
    );
    assert_eq!(
        schema.update_node(&age, ahead, None),
        Err(refused(&[], RuleIssue::SourceOutOfScope))
    );
    assert_eq!(
        schema.add_node(unknown, after(&notes)),
        Err(refused(&[], RuleIssue::SourceOutOfScope))
    );
    assert_eq!(schema, before);

    Ok(())
}

#[test]
fn a_condition_that_would_not_be_read_back_is_not_given_to_a_node() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let with = |condition| NodeAttributes {
        condition: Some(condition),
        ..text("Notes")
    };
    let malformed = |path: &[usize], reason| {
        Err(SchemaError::ConditionMalformed(ParseError {
            path: path.to_vec(),
            reason,
        }))
    };

    let empty = Condition::All(Vec::new());
    let without_operator = Condition::Any(vec![Condition::Rule(Rule {
        operator: None,
        source: Some(Column::Node(age.clone())),
        values: vec![Constant::Number(18.0)],
    })]);

    assert_eq!(
        schema.add_node(with(empty), after(&age)),
        malformed(&[], Malformed::EmptyGroup)
    );
    assert_eq!(
        schema.add_node(with(without_operator), after(&age)),
        malformed(&[1], Malformed::ValuesWithoutOperator)
    );

    Ok(())
}

#[test]
fn removing_a_source_leaves_the_conditions_on_it_to_complete() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let name = schema.add_node(text("Name"), after(&age))?;
    let on_both = json!(["and", [">=", column(&age), 18], ["present?", column(&name)]]);
    let notes = schema.add_node(shown_when(text("Notes"), on_both), after(&name))?;
    let on_name = json!(["blank?", column(&name)]);
    let closing = schema.add_node(shown_when(text("Closing"), on_name.clone()), after(&notes))?;

    let (_, incomplete) = schema.remove_node(&age, Children::Restrict)?;

    assert_eq!(incomplete, std::slice::from_ref(&notes));
    assert_eq!(
        condition_of(&schema, &notes),
        json!(["and", [">=", null, 18], ["present?", column(&name)]])
    );
    assert_eq!(condition_of(&schema, &closing), on_name);

    // A form that opened the node before doesn't save it over the condition it has now.
    assert_eq!(schema.check_edits(&notes, 0), Err(SchemaError::NodeChanged));
    schema.check_edits(&notes, 1)?;
    schema.check_edits(&closing, 0)?;

    Ok(())
}

#[test]
fn removing_a_section_takes_the_sources_it_holds_unless_they_stay() -> Result<(), SchemaError> {
    let mut schema = blank();
    let identity = schema.add_node(section("Identity"), first())?;
    let age = schema.add_node(integer("Age"), first_in(&identity))?;
    let adult = json!([">=", column(&age), 18]);
    let notes = schema.add_node(shown_when(text("Notes"), adult.clone()), after(&identity))?;
    let mut lifted = schema.clone();

    let (_, incomplete) = lifted.remove_node(&identity, Children::Lift)?;

    assert_eq!(incomplete, []);
    assert_eq!(condition_of(&lifted, &notes), adult);

    let (_, incomplete) = schema.remove_node(&identity, Children::Remove)?;

    assert_eq!(incomplete, std::slice::from_ref(&notes));
    assert_eq!(condition_of(&schema, &notes), json!([">=", null, 18]));

    Ok(())
}

#[test]
fn moving_a_node_or_its_source_past_the_other_leaves_its_condition_to_complete() -> Result<(), SchemaError> {
    let mut schema = blank();
    let identity = schema.add_node(section("Identity"), first())?;
    let age = schema.add_node(integer("Age"), after(&identity))?;
    let adult = json!([">=", column(&age), 18]);
    let notes = schema.add_node(shown_when(text("Notes"), adult.clone()), after(&age))?;
    let without_source = json!([">=", null, 18]);

    // The source is still ahead of the node, wherever it went.
    assert_eq!(schema.move_node(&age, first_in(&identity))?, []);
    assert_eq!(condition_of(&schema, &notes), adult);

    let mut moved = schema.clone();

    assert_eq!(moved.move_node(&notes, first())?, std::slice::from_ref(&notes));
    assert_eq!(condition_of(&moved, &notes), without_source);

    assert_eq!(schema.move_node(&age, after(&notes))?, std::slice::from_ref(&notes));
    assert_eq!(condition_of(&schema, &notes), without_source);

    // Nothing brings the source back to the rule.
    assert_eq!(schema.move_node(&age, first())?, []);
    assert_eq!(condition_of(&schema, &notes), without_source);

    Ok(())
}

#[test]
fn a_source_that_changes_type_keeps_the_rules_its_new_type_takes() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let born = schema.add_node(field("Born", of_type(NodeType::Date)), after(&age))?;
    let on_age = json!(["or", [">=", column(&age), 18], ["present?", column(&age)]]);
    let notes = schema.add_node(shown_when(text("Notes"), on_age.clone()), after(&born))?;
    let on_born = json!(["<", column(&born), "2008-01-01"]);
    let closing = schema.add_node(shown_when(text("Closing"), on_born), after(&notes))?;

    // A decimal number compares like a whole one.
    assert_eq!(
        schema.update_node(&age, field("Age", of_type(NodeType::Float)), None)?,
        []
    );
    assert_eq!(condition_of(&schema, &notes), on_age);

    // A text is only there or not: the operator goes, with the value that was its own.
    assert_eq!(
        schema.update_node(&age, text("Age"), None)?,
        std::slice::from_ref(&notes)
    );
    assert_eq!(
        condition_of(&schema, &notes),
        json!(["or", [null, column(&age)], ["present?", column(&age)]])
    );

    // A date and a time compares like a date, to values that are written with a time.
    let moment = field("Born", of_type(NodeType::DateTime));

    assert_eq!(schema.update_node(&born, moment, None)?, std::slice::from_ref(&closing));
    assert_eq!(condition_of(&schema, &closing), json!(["<", column(&born)]));

    Ok(())
}

/// A number counted in the unit: a decimal one, or a whole one.
fn height(node_type: NodeType, counted_in: Unit) -> NodeAttributes {
    let mut kind = of_type(node_type);

    if let NodeKind::Integer { unit, .. } | NodeKind::Float { unit, .. } = &mut kind {
        *unit = Some(counted_in);
    }

    field("Height", kind)
}

#[test]
fn a_large_whole_number_is_counted_exactly() {
    let number = 100_000_000_000_001.0;

    assert_eq!(
        Unit::Millimetre.count_in(number, Unit::Millimetre, 0),
        Some((number, number))
    );
    assert_eq!(
        Unit::Centimetre.count_in(number, Unit::Millimetre, 0),
        Some((number * 10.0, number * 10.0))
    );
    assert_eq!(Unit::Metre.count_in(0.07, Unit::Centimetre, 0), Some((7.0, 7.0)));
    assert_eq!(Unit::Metre.count_in(-1.5, Unit::Centimetre, 0), Some((-150.0, -150.0)));
}

#[test]
fn a_number_out_of_reach_is_not_counted() {
    assert_eq!(Unit::Metre.count_in(1e300, Unit::Centimetre, 0), None);
    assert_eq!(Unit::Metre.count_in(f64::NEG_INFINITY, Unit::Centimetre, 0), None);
    assert_eq!(Unit::Metre.count_in(f64::NAN, Unit::Centimetre, 0), None);
    // No unit is counted with more decimals than a number keeps.
    assert_eq!(Unit::Metre.count_in(1.5, Unit::Centimetre, 4), None);
}

#[test]
fn a_rule_counts_its_number_in_the_unit_its_source_is_given() -> Result<(), SchemaError> {
    use NodeType::{Float, Integer};
    use Unit::{Centimetre, Metre};

    let cases = [
        (
            ">=",
            150.0,
            height(Integer, Centimetre),
            height(Float, Metre),
            Some(1.5),
        ),
        ("=", 150.0, height(Integer, Centimetre), height(Float, Metre), Some(1.5)),
        (">=", 0.07, height(Float, Metre), height(Integer, Centimetre), Some(7.0)),
        // What a whole number can't be goes to the next one that takes the same answers.
        (
            ">=",
            150.0,
            height(Integer, Centimetre),
            height(Integer, Metre),
            Some(2.0),
        ),
        (
            "<",
            150.0,
            height(Integer, Centimetre),
            height(Integer, Metre),
            Some(2.0),
        ),
        (
            "<=",
            150.0,
            height(Integer, Centimetre),
            height(Integer, Metre),
            Some(1.0),
        ),
        (
            ">",
            150.0,
            height(Integer, Centimetre),
            height(Integer, Metre),
            Some(1.0),
        ),
        (
            "<=",
            -150.0,
            height(Integer, Centimetre),
            height(Integer, Metre),
            Some(-2.0),
        ),
        (
            "!=",
            200.0,
            height(Integer, Centimetre),
            height(Integer, Metre),
            Some(2.0),
        ),
        // No answer is equal to it, so it is left to complete.
        ("=", 150.0, height(Integer, Centimetre), height(Integer, Metre), None),
    ];

    for (operator, number, from, to, expected) in cases {
        let operator: Operator = operator.parse().expect("the operator exists");
        let rule = |source: &NodeId, number: Option<f64>| {
            rule(operator, source, number.map(Constant::Number).into_iter().collect())
        };

        let mut schema = blank();
        let source = schema.add_node(from, first())?;
        let shown = NodeAttributes {
            condition: Some(rule(&source, Some(number))),
            ..text("Notes")
        };
        let notes = schema.add_node(shown, after(&source))?;

        let incomplete = schema.update_node(&source, to, None)?;
        let node = schema.node(&notes).expect("the node exists");

        assert_eq!(
            node.attributes.condition,
            Some(rule(&source, expected)),
            "{operator} {number}"
        );
        assert_eq!(node.edits, 1);
        assert_eq!(incomplete, if expected.is_none() { vec![notes] } else { vec![] });
    }

    Ok(())
}

#[test]
fn a_rule_keeps_a_number_its_source_has_no_other_unit_to_count_in() -> Result<(), SchemaError> {
    let mut schema = blank();
    let source = schema.add_node(height(NodeType::Integer, Unit::Centimetre), first())?;
    let lacking = json!([
        "or",
        [">=", column(&source), 150],
        [">=", column(&source)],
        [null, null]
    ]);
    let notes = schema.add_node(shown_when(text("Notes"), lacking.clone()), after(&source))?;

    let kilograms = height(NodeType::Integer, Unit::Kilogram);
    let metres = height(NodeType::Integer, Unit::Metre);

    assert_eq!(schema.update_node(&source, kilograms, None)?, []);
    assert_eq!(schema.update_node(&source, integer("Height"), None)?, []);
    assert_eq!(schema.update_node(&source, metres, None)?, []);
    assert_eq!(condition_of(&schema, &notes), lacking);

    // Already lacking, the condition isn't told as left to complete by what only counts it.
    let millimetres = height(NodeType::Integer, Unit::Millimetre);

    assert_eq!(schema.update_node(&source, millimetres, None)?, []);
    assert_eq!(
        condition_of(&schema, &notes)[1],
        json!([">=", column(&source), 150_000])
    );

    Ok(())
}

#[test]
fn a_rule_loses_a_number_that_gets_too_large_in_the_unit_its_source_is_given() -> Result<(), SchemaError> {
    let mut schema = blank();
    let source = schema.add_node(height(NodeType::Integer, Unit::Kilometre), first())?;
    let far = json!([">=", column(&source), 9_000_000_000_000_i64]);
    let notes = schema.add_node(shown_when(text("Notes"), far), after(&source))?;

    let millimetres = height(NodeType::Integer, Unit::Millimetre);

    assert_eq!(
        schema.update_node(&source, millimetres, None)?,
        std::slice::from_ref(&notes)
    );
    assert_eq!(condition_of(&schema, &notes), json!([">=", column(&source)]));

    Ok(())
}

#[test]
fn a_rule_loses_the_options_its_source_no_longer_has() -> Result<(), SchemaError> {
    let mut schema = blank();
    let country = schema.add_node(choice("Country", &["France", "Belgium", "Canada"], &[]), first())?;
    let options = options_of(&schema, &country);
    let [france, belgium, canada] = options.as_slice() else {
        panic!("the choice has three options");
    };
    let (france, belgium, canada) = (france.as_str(), belgium.as_str(), canada.as_str());

    let nearby = json!(["in", column(&country), france, belgium]);
    let notes = schema.add_node(shown_when(text("Notes"), nearby), after(&country))?;
    let abroad = json!([
        "and",
        ["!=", column(&country), belgium],
        ["not-in", column(&country), canada]
    ]);
    let closing = schema.add_node(shown_when(text("Closing"), abroad), after(&notes))?;

    let without_belgium = choice("Country", &[france, canada], &options);

    // One option among several goes without leaving anything to complete.
    assert_eq!(
        schema.update_node(&country, without_belgium, None)?,
        std::slice::from_ref(&closing)
    );
    assert_eq!(condition_of(&schema, &notes), json!(["in", column(&country), france]));
    assert_eq!(
        condition_of(&schema, &closing),
        json!(["and", ["!=", column(&country)], ["not-in", column(&country), canada]])
    );
    assert_eq!(schema.check_edits(&notes, 0), Err(SchemaError::NodeChanged));

    Ok(())
}

#[test]
fn a_condition_that_lacks_no_more_than_it_did_is_not_told_as_left_to_complete() -> Result<(), SchemaError> {
    let mut schema = blank();
    let country = schema.add_node(choice("Country", &["France", "Belgium"], &[]), first())?;
    let options = options_of(&schema, &country);
    let [france, belgium] = options.as_slice() else {
        panic!("the choice has two options");
    };
    let (france, belgium) = (france.as_str(), belgium.as_str());

    let in_the_making = json!(["or", ["in", column(&country), france, belgium], [null, null]]);
    let notes = schema.add_node(shown_when(text("Notes"), in_the_making), after(&country))?;

    let without_belgium = choice("Country", &[france], &options);

    assert_eq!(schema.update_node(&country, without_belgium, None)?, []);
    assert_eq!(
        condition_of(&schema, &notes),
        json!(["or", ["in", column(&country), france], [null, null]])
    );

    Ok(())
}

#[test]
fn a_source_kept_to_the_reviewers_is_taken_from_the_conditions_of_the_nodes_for_everyone() -> Result<(), SchemaError> {
    let mut schema = blank();
    let identity = schema.add_node(section("Identity"), first())?;
    let age = schema.add_node(integer("Age"), first_in(&identity))?;
    let adult = json!([">=", column(&age), 18]);
    let notes = schema.add_node(shown_when(text("Notes"), adult.clone()), after(&identity))?;
    let review = schema.add_node(for_reviewers(shown_when(text("Review"), adult.clone())), after(&notes))?;

    // What a section for the reviewers holds is theirs with it.
    let incomplete = schema.update_node(&identity, for_reviewers(section("Identity")), None)?;

    assert_eq!(incomplete, std::slice::from_ref(&notes));
    assert_eq!(condition_of(&schema, &notes), json!([">=", null, 18]));
    assert_eq!(condition_of(&schema, &review), adult);

    Ok(())
}

#[test]
fn a_node_that_changes_keeps_its_condition_unless_it_is_given_another() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(for_reviewers(integer("Age")), first())?;
    let adult = json!([">=", column(&age), 18]);
    let review = schema.add_node(for_reviewers(shown_when(text("Review"), adult.clone())), after(&age))?;

    // Opened to everyone with the condition it had, the node loses what it can no longer refer to.
    let opened = shown_when(text("Review"), adult.clone());

    assert_eq!(
        schema.clone().update_node(&review, opened, None)?,
        std::slice::from_ref(&review)
    );

    // Given another condition as it is opened, it is refused the one it can't have.
    let minor = shown_when(text("Review"), json!(["<", column(&age), 18]));

    assert_eq!(
        schema.update_node(&review, minor, None),
        Err(refused(&[], RuleIssue::SourceOutOfScope))
    );

    Ok(())
}

#[test]
fn a_schema_is_not_complete_while_a_condition_lacks_something() -> Result<(), SchemaError> {
    let mut schema = blank();
    let age = schema.add_node(integer("Age"), first())?;
    let notes = schema.add_node(shown_when(text("Notes"), json!([">=", column(&age)])), after(&age))?;
    let incomplete = SchemaIssue::IncompleteCondition {
        id: notes.clone(),
        label: "Notes".to_owned(),
    };

    assert_eq!(schema.issues(now()), std::slice::from_ref(&incomplete));

    schema.update_node(&notes, shown_when(text("Notes"), json!([">=", column(&age), 18])), None)?;

    assert_eq!(schema.issues(now()), []);

    schema.remove_node(&age, Children::Restrict)?;

    assert_eq!(schema.issues(now()), [incomplete]);

    Ok(())
}
