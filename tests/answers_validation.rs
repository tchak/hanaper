use std::collections::{HashMap, HashSet};

use app::models::schema::condition::Value;
use app::models::schema::{Answered, Audience, Layout, NodeId, NodeType};
use app::models::validation::{Requirement, unmet};
use app::models::{RowId, Schema};
use laravel::time::civil;
use serde::Deserialize;
use serde_json::Value as Json;

/// What the answers to a form are held to once it is submitted, here and in the form.
#[derive(Deserialize)]
struct Vectors {
    now: civil::DateTime,
    schema: Schema,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    /// Whom the fields it asks of are for: everyone, when it doesn't say.
    #[serde(default)]
    audience: Audience,
    /// The answers by the keys of their fields, each written the way the type of its field is.
    values: HashMap<String, Json>,
    rows: HashMap<NodeId, Vec<RowId>>,
    unmet: Vec<(NodeId, Option<RowId>, Requirement)>,
}

/// The answers of a case, as the schema's fields read them: a switch is off until it is on, as it
/// is in a form.
struct Given {
    values: HashMap<(NodeId, Option<RowId>), Value>,
    rows: HashMap<NodeId, Vec<RowId>>,
    switches: HashSet<NodeId>,
}

impl Answered for Given {
    fn rows(&self, repetition: &NodeId) -> &[RowId] {
        self.rows.get(repetition).map_or(&[], Vec::as_slice)
    }

    fn value(&self, field: &NodeId, row: Option<&RowId>) -> Option<Value> {
        let value = self.values.get(&(field.clone(), row.cloned())).cloned();

        value.or_else(|| self.switches.contains(field).then_some(Value::Boolean(false)))
    }
}

fn vectors() -> Vectors {
    serde_json::from_str(include_str!("fixtures/validation.json")).expect("the vectors are well written")
}

fn given(schema: &Schema, case: &Case) -> Given {
    let types: HashMap<&NodeId, NodeType> = schema
        .placed()
        .into_iter()
        .map(|place| (&place.node.id, place.node.attributes.kind.node_type()))
        .collect();

    let values = case
        .values
        .iter()
        .map(|(key, written)| {
            let (field, row) = match key.split_once(':') {
                Some((field, row)) => (field, Some(RowId::from(row.to_owned()))),
                None => (key.as_str(), None),
            };
            let field = NodeId::from(field.to_owned());
            let value =
                answer(types[&field], written).unwrap_or_else(|| panic!("{}: {key} is well written", case.name));

            ((field, row), value)
        })
        .collect();

    Given {
        values,
        rows: case.rows.clone(),
        switches: types
            .into_iter()
            .filter(|(_, node_type)| *node_type == NodeType::Boolean)
            .map(|(id, _)| id.clone())
            .collect(),
    }
}

/// The answer to a field of the type that the vectors write this way.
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

#[test]
fn the_answers_meet_what_the_schema_asks_as_the_vectors_have_it() {
    let vectors = vectors();

    for case in &vectors.cases {
        let answers = given(&vectors.schema, case);
        let hidden = vectors.schema.hidden(&answers);

        let found: Vec<_> = unmet(&vectors.schema, case.audience, &answers, &hidden, vectors.now)
            .into_iter()
            .map(|unmet| (unmet.field, unmet.row, unmet.requirement))
            .collect();

        assert_eq!(found, case.unmet, "{}", case.name);
    }
}
