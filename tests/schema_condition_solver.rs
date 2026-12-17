use app::models::Schema;
use app::models::schema::condition::{Column, Condition, Contradiction};
use app::models::schema::{
    Audience, ChoiceOption, ChoiceOptions, NodeAttributes, NodeId, NodeKind, OptionId, Position, SchemaError,
};
use laravel::time::civil::{self, date};
use serde_json::{Value as Json, json};

/// The moment the conditions are looked at: a date in the past is one up to its day.
fn now() -> civil::DateTime {
    date(2026, 5, 10).at(14, 30, 45, 0)
}

/// A form of fields, in their order, and of a node after them that a condition is for.
struct Form {
    schema: Schema,
    fields: Vec<NodeId>,
    target: NodeId,
}

impl Form {
    fn of(kinds: impl IntoIterator<Item = NodeKind>) -> Result<Self, SchemaError> {
        let mut schema = Schema::default();
        let mut fields: Vec<NodeId> = Vec::new();
        let text = NodeKind::Text {
            required: false,
            max_length: None,
        };

        for kind in kinds.into_iter().chain([text]) {
            let attributes = NodeAttributes {
                label: format!("Field {}", fields.len()),
                description: None,
                audience: Audience::Everyone,
                condition: None,
                kind,
            };
            let at = Position {
                parent: None,
                after: fields.last().cloned(),
            };

            fields.push(schema.add_node(attributes, at)?);
        }

        let target = fields.pop().expect("the node the condition is for was added last");

        Ok(Form { schema, fields, target })
    }

    /// How a rule writes the field at the index as its source.
    fn column(&self, index: usize) -> String {
        Column::Node(self.fields[index].clone()).to_string()
    }

    /// The options the field at the index lists.
    fn options(&self, index: usize) -> Vec<OptionId> {
        let field = self.schema.node(&self.fields[index]).expect("the field exists");
        let options = field
            .attributes
            .kind
            .inline_options()
            .expect("the field lists its options");

        options.iter().map(|option| option.id.clone()).collect()
    }

    /// What keeps the condition from ever holding on the node after the fields.
    fn contradictions(&self, condition: &Condition) -> Result<Vec<Contradiction>, SchemaError> {
        let scope = self.schema.condition_scope(&self.target)?;
        let resolved = condition.check(&scope).expect("the condition lacks nothing");

        Ok(resolved.contradictions(&scope, now()))
    }

    /// The rules at the places leaving the field at the index nothing to be.
    fn at_odds(&self, index: usize, rules: &[&[usize]], limited: bool) -> Contradiction {
        Contradiction {
            column: Column::Node(self.fields[index].clone()),
            rules: rules.iter().map(|place| place.to_vec()).collect(),
            limited,
        }
    }
}

fn written(condition: Json) -> Condition {
    Condition::parse(&condition).expect("the condition is well written")
}

fn integer() -> NodeKind {
    bounded(false, None, None)
}

fn bounded(positive: bool, min: Option<i64>, max: Option<i64>) -> NodeKind {
    NodeKind::Integer {
        required: false,
        positive,
        min,
        max,
        unit: None,
    }
}

fn choice(labels: &[&str]) -> NodeKind {
    let items = labels.iter().map(|label| ChoiceOption {
        id: OptionId::default(),
        label: label.to_string(),
        value: None,
    });

    NodeKind::Choice {
        required: false,
        options: ChoiceOptions::Inline { items: items.collect() },
    }
}

#[test]
fn a_condition_that_can_hold_has_nothing_against_it() -> Result<(), SchemaError> {
    let form = Form::of([integer(), integer()])?;
    let (age, height) = (form.column(0), form.column(1));

    for condition in [
        json!([">=", age, 18]),
        json!(["and", [">=", age, 18], ["<", age, 65], ["blank?", height]]),
        json!(["or", [">=", age, 18], ["<", age, 10]]),
    ] {
        assert_eq!(form.contradictions(&written(condition.clone()))?, [], "{condition}");
    }

    Ok(())
}

#[test]
fn rules_that_leave_a_field_nothing_to_be_are_told_by_their_places() -> Result<(), SchemaError> {
    let form = Form::of([integer(), integer()])?;
    let (age, height) = (form.column(0), form.column(1));

    let condition = written(json!(["and", [">=", age, 18], ["present?", height], ["<", age, 10]]));

    assert_eq!(
        form.contradictions(&condition)?,
        [form.at_odds(0, &[&[0], &[2]], false)]
    );

    Ok(())
}

#[test]
fn each_field_is_told_on_its_own() -> Result<(), SchemaError> {
    let form = Form::of([integer(), integer(), integer()])?;
    let (age, height, weight) = (form.column(0), form.column(1), form.column(2));

    let condition = written(json!([
        "and",
        ["blank?", height],
        ["=", age, 2],
        [">", weight, 0],
        ["=", age, 3],
        [">", height, 100]
    ]));

    assert_eq!(
        form.contradictions(&condition)?,
        [
            form.at_odds(1, &[&[0], &[4]], false),
            form.at_odds(0, &[&[1], &[3]], false)
        ]
    );

    Ok(())
}

#[test]
fn a_rule_at_odds_with_the_limits_of_its_field_is_told_as_such() -> Result<(), SchemaError> {
    let form = Form::of([bounded(true, None, Some(5))])?;
    let age = form.column(0);

    // A rule on its own is at no place.
    assert_eq!(
        form.contradictions(&written(json!([">", age, 5])))?,
        [form.at_odds(0, &[&[]], true)]
    );
    assert_eq!(
        form.contradictions(&written(json!(["and", ["<", age, 0], ["present?", age]])))?,
        [form.at_odds(0, &[&[0], &[1]], true)]
    );
    assert_eq!(form.contradictions(&written(json!([">=", age, 5])))?, []);

    // Rules that no limits would let hold together are at odds with each other.
    assert_eq!(
        form.contradictions(&written(json!(["and", [">", age, 6], ["<", age, 3]])))?,
        [form.at_odds(0, &[&[0], &[1]], false)]
    );

    Ok(())
}

#[test]
fn a_date_in_the_past_is_not_after_the_day_the_condition_is_looked_at() -> Result<(), SchemaError> {
    let past = NodeKind::Date {
        required: false,
        past: true,
        min: None,
        max: None,
    };
    let form = Form::of([past])?;
    let birth = form.column(0);

    assert_eq!(form.contradictions(&written(json!([">=", birth, "2026-05-10"])))?, []);
    assert_eq!(
        form.contradictions(&written(json!([">", birth, "2026-05-10"])))?,
        [form.at_odds(0, &[&[]], true)]
    );

    Ok(())
}

#[test]
fn a_choice_is_not_two_of_its_options() -> Result<(), SchemaError> {
    let form = Form::of([choice(&["Red", "Green", "Blue"])])?;
    let colour = form.column(0);
    let [red, green, blue] = &form.options(0)[..] else {
        panic!("the choice lists three options");
    };

    assert_eq!(
        form.contradictions(&written(json!(["and", ["=", colour, red], ["=", colour, green]])))?,
        [form.at_odds(0, &[&[0], &[1]], false)]
    );
    assert_eq!(
        form.contradictions(&written(json!([
            "and",
            ["in", colour, red, green],
            ["not-in", colour, green, blue]
        ])))?,
        []
    );
    assert_eq!(
        form.contradictions(&written(json!(["not-in", colour, red, green, blue])))?,
        [form.at_odds(0, &[&[]], false)]
    );

    Ok(())
}

#[test]
fn an_or_holds_as_long_as_one_of_its_rules_can() -> Result<(), SchemaError> {
    let form = Form::of([bounded(true, None, Some(150)), integer()])?;
    let (age, height) = (form.column(0), form.column(1));

    assert_eq!(
        form.contradictions(&written(json!(["or", [">", age, 200], [">", height, 200]])))?,
        []
    );

    // Each of its rules is one way to hold, and is told when none of them is.
    assert_eq!(
        form.contradictions(&written(json!(["or", [">", age, 200], ["<", age, 0]])))?,
        [form.at_odds(0, &[&[0]], true), form.at_odds(0, &[&[1]], true)]
    );

    Ok(())
}

#[test]
fn an_or_is_read_with_the_rules_around_it() -> Result<(), SchemaError> {
    let form = Form::of([integer()])?;
    let age = form.column(0);
    let around = |rule: Json, either: Json| Condition::All(vec![written(rule), written(either)]);

    // Neither rule of the `or` is at odds with itself: one of them holds where the `or` is.
    assert_eq!(
        form.contradictions(&around(
            json!([">", age, 1]),
            json!(["or", ["=", age, 0], ["=", age, 5]])
        ))?,
        []
    );
    assert_eq!(
        form.contradictions(&around(
            json!([">", age, 5]),
            json!(["or", ["=", age, 0], ["=", age, 1]])
        ))?,
        [
            form.at_odds(0, &[&[0], &[1, 0]], false),
            form.at_odds(0, &[&[0], &[1, 1]], false)
        ]
    );

    Ok(())
}

/// An `or` on each of the fields, either rule of which can hold.
fn open_choices(form: &Form) -> Vec<Condition> {
    let either = |index: usize| json!(["or", [">", form.column(index), 0], ["<", form.column(index), 0]]);

    (0..form.fields.len() - 1).map(either).map(written).collect()
}

/// The condition that can't hold, on the last of the fields, set where it only shows once
/// every `or` ahead of it is opened.
fn dead_end(form: &Form) -> Condition {
    let last = form.column(form.fields.len() - 1);

    Condition::Any(vec![written(json!(["and", [">", last, 5], ["<", last, 3]]))])
}

#[test]
fn what_ends_several_ways_to_hold_is_told_once() -> Result<(), SchemaError> {
    let form = Form::of(vec![integer(); 6])?;
    let mut parts = open_choices(&form);
    parts.push(dead_end(&form));

    assert_eq!(
        form.contradictions(&Condition::All(parts))?,
        [form.at_odds(5, &[&[5, 0, 0], &[5, 0, 1]], false)]
    );

    Ok(())
}

#[test]
fn a_condition_with_too_many_ways_to_hold_is_taken_to_hold() -> Result<(), SchemaError> {
    let form = Form::of(vec![integer(); 15])?;
    let mut parts = open_choices(&form);
    parts.push(dead_end(&form));

    assert_eq!(form.contradictions(&Condition::All(parts))?, []);

    Ok(())
}

#[test]
fn the_or_on_a_field_the_rules_narrow_is_opened_first() -> Result<(), SchemaError> {
    let form = Form::of(vec![integer(); 15])?;
    let last = form.column(14);
    let mut parts = open_choices(&form);
    parts.push(written(json!([">", last, 5])));
    parts.push(written(json!(["or", ["<", last, 3], ["<", last, 2]])));

    // Opened last, it would be tried with every way the others have to hold, to no end.
    assert_eq!(
        form.contradictions(&Condition::All(parts))?,
        [
            form.at_odds(14, &[&[14], &[15, 0]], false),
            form.at_odds(14, &[&[14], &[15, 1]], false)
        ]
    );

    Ok(())
}
