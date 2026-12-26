use std::collections::{HashMap, HashSet};
use std::iter;
use std::time::{Duration, Instant};

use app::models::Schema;
use app::models::schema::condition::{Column, Condition, Contradiction, NeverHolds, OtherRule, Resolved, Value};
use app::models::schema::{
    Audience, ChoiceOption, ChoiceOptions, Node, NodeAttributes, NodeId, NodeKind, OptionId, Position, SchemaError,
    SchemaIssue,
};
use laravel::time::civil::{self, date};
use serde_json::{Value as Json, json};

use crate::support;

use support::{after, blank, first};

/// The moment the conditions are looked at: a date in the past is one up to its day.
fn now() -> civil::DateTime {
    date(2026, 5, 10).at(14, 30, 45, 0)
}

/// The place of a condition an `or` never holds by, and what keeps it from holding.
type DeadEnd = (Vec<usize>, Vec<Contradiction>);

/// A form of fields, in their order, and of a node after them that a condition is for.
struct Form {
    schema: Schema,
    fields: Vec<NodeId>,
    target: NodeId,
}

impl Form {
    fn of(kinds: impl IntoIterator<Item = NodeKind>) -> Result<Self, SchemaError> {
        let mut schema = blank();
        let target = schema.add_node(attributes("Target", text()), first())?;
        let mut form = Form {
            schema,
            fields: Vec::new(),
            target,
        };

        for kind in kinds {
            form.add(kind)?;
        }

        Ok(form)
    }

    /// Adds a field after the others, and tells its index.
    fn add(&mut self, kind: NodeKind) -> Result<usize, SchemaError> {
        let at = self.fields.last().map_or_else(first, after);
        let label = format!("Field {}", self.fields.len());

        self.fields.push(self.schema.add_node(attributes(&label, kind), at)?);

        Ok(self.fields.len() - 1)
    }

    /// Adds a field that is only shown when the condition holds.
    fn shown_when(&mut self, kind: NodeKind, condition: Json) -> Result<usize, SchemaError> {
        let index = self.add(kind)?;
        self.show_when(&self.fields[index].clone(), &written(condition))?;

        Ok(index)
    }

    fn show_when(&mut self, id: &NodeId, condition: &Condition) -> Result<(), SchemaError> {
        let mut attributes = self.schema.node(id).expect("the node exists").attributes.clone();
        attributes.condition = Some(condition.clone());
        self.schema.update_node(id, attributes, None)?;

        Ok(())
    }

    /// Keeps the node to the audience.
    fn keep_to(&mut self, id: &NodeId, audience: Audience) -> Result<(), SchemaError> {
        let mut attributes = self.schema.node(id).expect("the node exists").attributes.clone();
        attributes.audience = audience;
        self.schema.update_node(id, attributes, None)?;

        Ok(())
    }

    fn audience(&self, id: &NodeId) -> Audience {
        self.schema.node(id).expect("the node exists").attributes.audience
    }

    /// Those of the first fields that a node for the audience can depend on: the ones its
    /// audience sees.
    fn seen_by(&self, audience: Audience, fields: usize) -> Vec<usize> {
        let is_seen = |index: &usize| {
            audience == Audience::Reviewers || self.audience(&self.fields[*index]) == Audience::Everyone
        };

        (0..fields).filter(is_seen).collect()
    }

    /// Puts the node, which nothing holds, in a section of its own that is only shown when the
    /// condition holds.
    fn section_around(&mut self, id: &NodeId, condition: Json) -> Result<NodeId, SchemaError> {
        self.section_for(Audience::Everyone, id, condition)
    }

    /// The same, in a section for the audience.
    fn section_for(&mut self, audience: Audience, id: &NodeId, condition: Json) -> Result<NodeId, SchemaError> {
        let section = NodeAttributes {
            audience,
            condition: Some(written(condition)),
            ..attributes("Section", NodeKind::Section)
        };
        let section = self.schema.add_node(section, after(id))?;
        let inside = Position {
            parent: Some(section.clone()),
            after: None,
        };

        self.schema.move_node(id, inside)?;

        Ok(section)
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

        options.iter().map(|item| item.option.id.clone()).collect()
    }

    /// What would never hold of the node after the fields, were it only shown when the condition
    /// holds.
    fn never_holding(&self, condition: &Condition) -> Result<Vec<NeverHolds>, SchemaError> {
        let mut form = Form {
            schema: self.schema.clone(),
            fields: self.fields.clone(),
            target: self.target.clone(),
        };
        form.show_when(&self.target, condition)?;

        let mut found = form.schema.never_holding(now());
        found.retain(|found| found.node == self.target);

        Ok(found)
    }

    /// What would keep the node after the fields from ever being shown, were it only shown when
    /// the condition holds.
    fn contradictions(&self, condition: &Condition) -> Result<Vec<Contradiction>, SchemaError> {
        let found = self.never_holding(condition)?;
        let as_a_whole = found.into_iter().find(|found| found.place.is_empty());

        Ok(as_a_whole.map(|found| found.contradictions).unwrap_or_default())
    }

    /// The places of the conditions that an `or` of the condition would never hold by, were the
    /// node after the fields only shown when the condition holds, each with what keeps it from
    /// holding.
    fn dead_ends(&self, condition: &Condition) -> Result<Vec<DeadEnd>, SchemaError> {
        let found = self.never_holding(condition)?;
        let parts = found.into_iter().filter(|found| !found.place.is_empty());

        Ok(parts.map(|found| (found.place, found.contradictions)).collect())
    }

    /// The nodes that are never shown.
    fn never_shown(&self) -> Vec<NodeId> {
        let mut found = self.schema.never_holding(now());
        found.retain(|found| found.place.is_empty());

        found.into_iter().map(|found| found.node).collect()
    }

    /// The rules of the node after the fields, at the places, leaving the field at the index
    /// nothing to be.
    fn at_odds(&self, index: usize, rules: &[&[usize]], limited: bool) -> Contradiction {
        Contradiction {
            column: Column::Node(self.fields[index].clone()),
            rules: rules.iter().map(|place| place.to_vec()).collect(),
            others: Vec::new(),
            limited,
        }
    }

    /// The same, with the rules of other nodes.
    fn at_odds_with(&self, index: usize, rules: &[&[usize]], others: &[OtherRule]) -> Contradiction {
        Contradiction {
            others: others.to_vec(),
            ..self.at_odds(index, rules, false)
        }
    }

    /// The rule of the field at the index, at the place, that the rule at the other place needs
    /// to hold.
    fn rule_of(&self, index: usize, place: &[usize], needed_by: &[usize]) -> OtherRule {
        OtherRule {
            node: self.fields[index].clone(),
            place: place.to_vec(),
            needed_by: Some(needed_by.to_vec()),
        }
    }
}

fn attributes(label: &str, kind: NodeKind) -> NodeAttributes {
    NodeAttributes {
        label: label.to_owned(),
        description: None,
        audience: Audience::Everyone,
        read_only: false,
        condition: None,
        kind,
    }
}

fn written(condition: Json) -> Condition {
    Condition::parse(&condition).expect("the condition is well written")
}

/// A condition that holds when the rules all do.
fn all(rules: Vec<Json>) -> Condition {
    written(Json::Array(iter::once(json!("and")).chain(rules).collect()))
}

fn text() -> NodeKind {
    NodeKind::Text {
        required: false,
        max_length: None,
    }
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
        options: ChoiceOptions::inline(items),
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
fn a_rule_that_an_or_never_holds_by_is_told() -> Result<(), SchemaError> {
    let form = Form::of([bounded(true, None, Some(150)), integer()])?;
    let (age, height) = (form.column(0), form.column(1));

    let condition = written(json!(["or", [">", age, 200], [">", height, 200], ["<", age, 0]]));

    assert_eq!(form.contradictions(&condition)?, []);
    assert_eq!(
        form.dead_ends(&condition)?,
        [
            (vec![0], vec![form.at_odds(0, &[&[0]], true)]),
            (vec![2], vec![form.at_odds(0, &[&[2]], true)])
        ]
    );

    // Nothing is told of an `or` that holds by any of its rules.
    let condition = written(json!(["or", [">", age, 100], [">", height, 200]]));
    assert_eq!(form.never_holding(&condition)?, []);

    // A node that is never shown is told as a whole, not rule by rule.
    let condition = written(json!(["or", [">", age, 200], ["<", age, 0]]));
    assert_eq!(form.dead_ends(&condition)?, []);

    Ok(())
}

#[test]
fn a_rule_of_an_or_is_held_to_all_that_the_node_takes_to_be_shown() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let pension = form.shown_when(integer(), json!([">=", age, 65]))?;
    let section = form.section_around(&form.target.clone(), json!(["<", age, 60]))?;
    let of_section = OtherRule {
        node: section,
        place: Vec::new(),
        needed_by: None,
    };

    let condition = written(json!([
        "or",
        [">", form.column(pension), 0],
        ["<", age, 30],
        [">=", age, 60]
    ]));
    let of_pension = form.rule_of(pension, &[], &[0]);

    assert_eq!(form.contradictions(&condition)?, []);
    assert_eq!(
        form.dead_ends(&condition)?,
        [
            (
                vec![0],
                vec![form.at_odds_with(0, &[], &[of_section.clone(), of_pension])]
            ),
            (vec![2], vec![form.at_odds_with(0, &[&[2]], &[of_section])])
        ]
    );

    Ok(())
}

#[test]
fn a_rule_that_an_or_never_holds_by_is_told_once_where_it_is() -> Result<(), SchemaError> {
    let mut form = Form::of([bounded(true, None, Some(150))])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!(["or", [">", age, 200], [">=", age, 18]]))?;

    assert_eq!(
        form.schema.never_holding(now()),
        [NeverHolds {
            node: form.fields[salary].clone(),
            place: vec![0],
            contradictions: vec![form.at_odds(0, &[&[0]], true)],
        }]
    );

    // What needs the node shown reads its `or` without the rule.
    let condition = written(json!(["and", [">", form.column(salary), 0], ["<", age, 10]]));

    assert_eq!(
        form.contradictions(&condition)?,
        [form.at_odds_with(0, &[&[1]], &[form.rule_of(salary, &[1], &[0])])]
    );

    Ok(())
}

#[test]
fn a_rule_needs_its_source_to_be_shown() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!([">=", age, 18]))?;
    let salary = (salary, form.column(salary));

    assert_eq!(
        form.contradictions(&written(json!(["and", [">", salary.1, 0], ["<", age, 65]])))?,
        []
    );

    // The condition of the source is brought once, however many rules need it.
    assert_eq!(
        form.contradictions(&written(json!([
            "and",
            [">", salary.1, 0],
            ["<", salary.1, 1000],
            ["<", age, 10]
        ])))?,
        [form.at_odds_with(0, &[&[2]], &[form.rule_of(salary.0, &[], &[0])])]
    );

    Ok(())
}

#[test]
fn only_blank_holds_of_a_source_that_is_not_shown() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!([">=", age, 18]))?;
    let salary = form.column(salary);

    assert_eq!(
        form.contradictions(&written(json!(["and", ["blank?", salary], ["<", age, 10]])))?,
        []
    );

    Ok(())
}

#[test]
fn sources_that_are_never_shown_together_are_told() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!([">=", age, 18]))?;
    let school = form.shown_when(text(), json!(["<", age, 10]))?;

    let condition = written(json!([
        "and",
        [">", form.column(salary), 0],
        ["present?", form.column(school)]
    ]));

    assert_eq!(
        form.contradictions(&condition)?,
        [form.at_odds_with(
            0,
            &[],
            &[form.rule_of(salary, &[], &[0]), form.rule_of(school, &[], &[1])]
        )]
    );

    Ok(())
}

#[test]
fn what_a_source_needs_to_be_shown_is_needed_in_turn() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!(["and", [">=", age, 18], ["<", age, 65]]))?;
    let employer = form.shown_when(text(), json!([">", form.column(salary), 0]))?;

    let condition = written(json!(["and", ["<", age, 10], ["present?", form.column(employer)]]));

    assert_eq!(
        form.contradictions(&condition)?,
        [form.at_odds_with(
            0,
            &[&[0]],
            &[form.rule_of(salary, &[0], &[1]), form.rule_of(salary, &[1], &[1])]
        )]
    );

    Ok(())
}

#[test]
fn a_node_is_only_shown_along_with_what_holds_it() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let target = form.target.clone();
    let inner = form.section_around(&target, json!([">=", age, 18]))?;
    let outer = form.section_around(&inner, json!(["present?", age]))?;
    let held = |node: &NodeId| OtherRule {
        node: node.clone(),
        place: Vec::new(),
        needed_by: None,
    };

    // A node without a condition is shown whenever what holds it is.
    assert_eq!(form.never_shown(), []);
    assert_eq!(form.contradictions(&written(json!(["<", age, 65])))?, []);
    assert_eq!(
        form.contradictions(&written(json!(["<", age, 10])))?,
        [form.at_odds_with(0, &[&[]], &[held(&inner), held(&outer)])]
    );
    assert_eq!(
        form.contradictions(&written(json!(["blank?", age])))?,
        [form.at_odds_with(0, &[&[]], &[held(&inner), held(&outer)])]
    );

    Ok(())
}

#[test]
fn a_source_is_only_shown_along_with_what_holds_it() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.add(integer())?;
    let section = form.section_around(&form.fields[salary].clone(), json!([">=", age, 18]))?;

    let condition = written(json!(["and", ["<", age, 10], [">", form.column(salary), 0]]));
    let of_section = OtherRule {
        node: section,
        place: Vec::new(),
        needed_by: Some(vec![1]),
    };

    assert_eq!(
        form.contradictions(&condition)?,
        [form.at_odds_with(0, &[&[0]], &[of_section])]
    );

    Ok(())
}

#[test]
fn each_rule_of_an_or_is_read_with_what_its_source_needs() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!([">=", age, 18]))?;
    let pension = form.shown_when(integer(), json!([">=", age, 65]))?;
    let either = written(json!([
        "or",
        [">", form.column(salary), 0],
        [">", form.column(pension), 0]
    ]));

    assert_eq!(form.contradictions(&either)?, []);

    let section = form.section_around(&form.target.clone(), json!(["<", age, 10]))?;
    let of_section = OtherRule {
        node: section,
        place: Vec::new(),
        needed_by: None,
    };

    assert_eq!(
        form.contradictions(&either)?,
        [
            form.at_odds_with(0, &[], &[of_section.clone(), form.rule_of(salary, &[], &[0])]),
            form.at_odds_with(0, &[], &[of_section, form.rule_of(pension, &[], &[1])])
        ]
    );

    Ok(())
}

#[test]
fn an_or_is_read_with_the_rules_around_it() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let shown = form.shown_when(text(), json!(["or", ["=", age, 0], ["=", age, 5]]))?;
    let needed = json!(["present?", form.column(shown)]);

    // Neither rule of the `or` is at odds with itself: one of them holds where the `or` is.
    assert_eq!(
        form.contradictions(&all(vec![json!([">", age, 1]), needed.clone()]))?,
        []
    );
    assert_eq!(
        form.contradictions(&all(vec![json!([">", age, 5]), needed]))?,
        [
            form.at_odds_with(0, &[&[0]], &[form.rule_of(shown, &[0], &[1])]),
            form.at_odds_with(0, &[&[0]], &[form.rule_of(shown, &[1], &[1])])
        ]
    );

    Ok(())
}

/// Adds a text for each of the fields but the last, shown under an `or` on the field, either
/// rule of which can hold, and tells the rules that need each of the texts shown.
fn open_choices(form: &mut Form) -> Result<Vec<Json>, SchemaError> {
    let fields = 0..form.fields.len() - 1;

    let needed = fields.map(|index| {
        let either = json!(["or", [">", form.column(index), 0], ["<", form.column(index), 0]]);
        let shown = form.shown_when(text(), either)?;

        Ok(json!(["present?", form.column(shown)]))
    });

    needed.collect()
}

/// Adds two texts that are never shown together, which only shows once the `or` on the field
/// that each is shown under is opened, and tells the texts.
fn dead_end(form: &mut Form, field: usize) -> Result<(usize, usize), SchemaError> {
    let last = form.column(field);
    let above = form.shown_when(text(), json!(["or", [">", last, 5], [">", last, 6]]))?;
    let below = form.shown_when(text(), json!(["or", ["<", last, 3], ["<", last, 2]]))?;

    Ok((above, below))
}

#[test]
fn what_ends_several_ways_to_hold_is_told_once() -> Result<(), SchemaError> {
    let mut form = Form::of(vec![integer(); 6])?;
    let mut rules = open_choices(&mut form)?;
    let (above, below) = dead_end(&mut form, 5)?;
    rules.push(json!(["present?", form.column(above)]));
    rules.push(json!(["present?", form.column(below)]));

    let ends = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(over, under)| {
        let others = [form.rule_of(above, &[over], &[5]), form.rule_of(below, &[under], &[6])];

        form.at_odds_with(5, &[], &others)
    });

    assert_eq!(form.contradictions(&all(rules))?, ends);

    Ok(())
}

#[test]
fn a_node_with_too_many_ways_to_be_shown_is_taken_to_be() -> Result<(), SchemaError> {
    let mut form = Form::of(vec![integer(); 15])?;
    let mut rules = open_choices(&mut form)?;
    let (above, below) = dead_end(&mut form, 14)?;
    rules.push(json!(["present?", form.column(above)]));
    rules.push(json!(["present?", form.column(below)]));

    assert_eq!(form.contradictions(&all(rules))?, []);

    Ok(())
}

#[test]
fn what_a_long_chain_of_fields_needs_is_followed_to_its_end() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let mut last = form.shown_when(text(), json!(["or", [">=", age, 18]]))?;

    for _ in 0..300 {
        last = form.shown_when(text(), json!(["or", ["present?", form.column(last)]]))?;
    }

    let condition = written(json!(["and", ["present?", form.column(last)], ["<", age, 10]]));
    let started = Instant::now();
    let found = form.contradictions(&condition)?;

    assert_eq!(found, [form.at_odds_with(0, &[&[1]], &[form.rule_of(1, &[0], &[0])])]);
    // It takes far less, unless each field has the rules of all the others looked at again.
    assert!(started.elapsed() < Duration::from_secs(20), "{:?}", started.elapsed());

    Ok(())
}

#[test]
fn the_or_on_a_field_the_rules_narrow_is_opened_first() -> Result<(), SchemaError> {
    let mut form = Form::of(vec![integer(); 15])?;
    let last = form.column(14);
    let mut rules = open_choices(&mut form)?;
    let below = form.shown_when(text(), json!(["or", ["<", last, 3], ["<", last, 2]]))?;
    rules.push(json!([">", last, 5]));
    rules.push(json!(["present?", form.column(below)]));

    // Opened last, it would be tried with every way the others have to hold, to no end.
    assert_eq!(
        form.contradictions(&all(rules))?,
        [
            form.at_odds_with(14, &[&[14]], &[form.rule_of(below, &[0], &[15])]),
            form.at_odds_with(14, &[&[14]], &[form.rule_of(below, &[1], &[15])])
        ]
    );

    Ok(())
}

#[test]
fn what_is_wrong_is_told_once_where_it_is() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!(["and", [">", age, 65], ["<", age, 18]]))?;
    let target = form.target.clone();

    // Nothing more is wrong with what needs a node that is never shown.
    form.show_when(&target, &written(json!([">", form.column(salary), 0])))?;
    assert_eq!(form.never_shown(), [form.fields[salary].clone()]);

    // Nor with what a node that is never shown holds.
    let section = form.section_around(&target, json!(["and", ["blank?", age], ["present?", age]]))?;
    assert_eq!(form.never_shown(), [form.fields[salary].clone(), section]);

    Ok(())
}

#[test]
fn a_node_that_is_told_still_takes_what_holds_it_to_be_shown() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!(["<", age, 10]))?;
    let section = form.section_around(&form.fields[salary].clone(), json!([">=", age, 18]))?;
    let target = form.target.clone();

    form.show_when(&target, &written(json!([">", form.column(salary), 0])))?;
    assert_eq!(form.never_shown(), [form.fields[salary].clone()]);

    // Its own condition counts as one that holds, not that of the section.
    let condition = written(json!(["and", [">", form.column(salary), 0], ["<", age, 5]]));
    let of_section = OtherRule {
        node: section,
        place: Vec::new(),
        needed_by: Some(vec![0]),
    };

    assert_eq!(
        form.contradictions(&condition)?,
        [form.at_odds_with(0, &[&[1]], &[of_section])]
    );

    Ok(())
}

#[test]
fn a_condition_to_complete_counts_as_one_that_holds() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!(["and", [">", age, 65], ["<", age]]))?;

    let condition = written(json!(["and", [">", form.column(salary), 0], ["<", age, 18]]));

    assert_eq!(form.never_shown(), []);
    assert_eq!(form.contradictions(&condition)?, []);

    Ok(())
}

#[test]
fn a_schema_is_not_complete_while_a_condition_never_holds() -> Result<(), SchemaError> {
    let mut form = Form::of([bounded(true, None, Some(150))])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!(["or", [">", age, 200], [">=", age, 18]]))?;
    let pension = form.shown_when(integer(), json!(["and", [">=", age, 65], ["<", age, 60]]))?;
    let target = form.target.clone();
    form.show_when(&target, &written(json!(["<", age, 0])))?;

    assert_eq!(
        form.schema.issues(now()),
        [
            SchemaIssue::RulesNeverHold {
                id: form.fields[salary].clone(),
                label: "Field 1".to_owned(),
                rules: vec![NeverHolds {
                    node: form.fields[salary].clone(),
                    place: vec![0],
                    contradictions: vec![form.at_odds(0, &[&[0]], true)],
                }],
            },
            SchemaIssue::NeverShown {
                id: form.fields[pension].clone(),
                label: "Field 2".to_owned(),
                contradictions: vec![form.at_odds(0, &[&[0], &[1]], false)],
            },
            SchemaIssue::NeverShown {
                id: target,
                label: "Target".to_owned(),
                contradictions: vec![form.at_odds(0, &[&[]], true)],
            }
        ]
    );

    Ok(())
}

#[test]
fn what_never_holds_is_written_for_the_editor_of_the_form() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let salary = form.shown_when(integer(), json!([">=", age, 18]))?;
    let target = form.target.clone();
    form.show_when(
        &target,
        &written(json!(["and", [">", form.column(salary), 0], ["<", age, 10]])),
    )?;

    assert_eq!(
        json!(form.schema.issues(now())),
        json!([{
            "issue": "never_shown",
            "id": target,
            "label": "Target",
            "contradictions": [{
                "column": age,
                "rules": [[1]],
                "others": [{ "node": form.fields[salary], "place": [], "needed_by": [0] }],
                "limited": false,
            }],
        }])
    );

    Ok(())
}

#[test]
fn a_node_for_the_reviewers_is_held_to_the_fields_of_both_audiences() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let age = form.column(0);
    let grade = form.shown_when(integer(), json!([">=", age, 18]))?;
    let target = form.target.clone();
    form.keep_to(&form.fields[grade].clone(), Audience::Reviewers)?;
    form.keep_to(&target, Audience::Reviewers)?;

    assert_eq!(
        form.contradictions(&written(json!(["and", [">", form.column(grade), 0], ["<", age, 65]])))?,
        []
    );
    assert_eq!(
        form.contradictions(&written(json!(["and", [">", form.column(grade), 0], ["<", age, 10]])))?,
        [form.at_odds_with(0, &[&[1]], &[form.rule_of(grade, &[], &[0])])]
    );

    Ok(())
}

#[test]
fn a_node_for_everyone_is_not_held_to_a_field_for_the_reviewers() -> Result<(), SchemaError> {
    let mut form = Form::of([integer()])?;
    let grade = form.column(0);
    let target = form.target.clone();
    form.show_when(&target, &written(json!(["and", [">", grade, 5], ["<", grade, 3]])))?;

    assert_eq!(form.never_shown(), std::slice::from_ref(&target));

    // No change to a schema leaves it such a condition: it is one read as it was stored. The
    // rules are then to complete, whatever they would come to.
    let mut stored = json!(form.schema);
    let fields = &mut stored["nodes"][0]["children"];
    assert_eq!(fields[0]["id"], json!(form.fields[0]));
    fields[0]["audience"] = json!("reviewers");
    let schema: Schema = serde_json::from_value(stored.clone()).expect("the schema is well written");

    assert_eq!(schema.never_holding(now()), []);
    assert_eq!(
        schema.issues(now()),
        [SchemaIssue::IncompleteCondition {
            id: target.clone(),
            label: "Target".to_owned(),
        }]
    );

    // A node for the reviewers is held to the field, as it sees it.
    stored["nodes"][0]["children"][1]["audience"] = json!("reviewers");
    let schema: Schema = serde_json::from_value(stored).expect("the schema is well written");
    let never_shown = schema.never_holding(now()).into_iter().map(|found| found.node);

    assert_eq!(never_shown.collect::<Vec<_>>(), [target]);

    Ok(())
}

/// A die that rolls the same from one run to the next.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;

        (self.0 % sides as u64) as usize
    }

    fn pick<T: Clone>(&mut self, among: &[T]) -> T {
        among[self.roll(among.len())].clone()
    }
}

/// The numbers the rules and the limits of a drawn form are taken from. An integer is told
/// from another by them as long as it is one of `ANSWERS`.
const NUMBERS: [f64; 5] = [0.0, 0.5, 1.0, 1.5, 2.0];
const ANSWERS: [i64; 5] = [-1, 0, 1, 2, 3];

fn drawn_integer(dice: &mut Dice) -> NodeKind {
    bounded(
        dice.roll(2) == 0,
        dice.pick(&[None, None, Some(0), Some(1)]),
        dice.pick(&[None, None, Some(1), Some(2)]),
    )
}

/// A rule on one of the fields of the form.
fn drawn_rule(dice: &mut Dice, form: &Form, among: &[usize]) -> Json {
    let index = dice.pick(among);
    let column = form.column(index);
    let kind = &form
        .schema
        .node(&form.fields[index])
        .expect("the field exists")
        .attributes
        .kind;

    let operators: &[&str] = match kind {
        NodeKind::Integer { .. } => &["=", "!=", "<", "<=", ">", ">=", "blank?", "present?"],
        NodeKind::Choice { .. } => &["=", "!=", "in", "not-in", "blank?", "present?"],
        _ => &["blank?", "present?"],
    };

    match (dice.pick(operators), kind) {
        (operator @ ("blank?" | "present?"), _) => json!([operator, column]),
        (operator, NodeKind::Integer { .. }) => json!([operator, column, dice.pick(&NUMBERS)]),
        (operator @ ("in" | "not-in"), _) => {
            let options = form.options(index);
            let first = dice.roll(options.len());

            json!([operator, column, options[first], options[(first + 1) % options.len()]])
        }
        (operator, _) => json!([operator, column, dice.pick(&form.options(index))]),
    }
}

/// A condition on some of the fields of the form.
fn drawn_condition(dice: &mut Dice, form: &Form, among: &[usize]) -> Json {
    let mut rules: Vec<Json> = (0..=dice.roll(3)).map(|_| drawn_rule(dice, form, among)).collect();

    match rules.len() {
        1 => rules.remove(0),
        _ => Json::Array(iter::once(json!(dice.pick(&["and", "or"]))).chain(rules).collect()),
    }
}

/// Who a node of a drawn form is for: everyone, unless the form is one for both audiences.
fn drawn_audience(dice: &mut Dice, for_both: bool) -> Audience {
    match for_both && dice.roll(2) == 0 {
        true => Audience::Reviewers,
        false => Audience::Everyone,
    }
}

/// A form of a few fields, each shown under a condition on those ahead of it, as is the node
/// after them. Now and then one of them is in a section that has a condition as well. In a
/// form for both audiences, each node is for either and depends on the fields its audience
/// sees, but for the first field, which there is then always one to depend on.
fn drawn_form(dice: &mut Dice, for_both: bool) -> Result<Form, SchemaError> {
    let mut form = Form::of([
        drawn_integer(dice),
        drawn_integer(dice),
        choice(&["Red", "Green", "Blue"]),
    ])?;

    for index in 1..form.fields.len() {
        let field = form.fields[index].clone();
        form.keep_to(&field, drawn_audience(dice, for_both))?;
    }

    for _ in 0..3 {
        let integer = drawn_integer(dice);
        let kind = dice.pick(&[text(), integer]);
        let audience = drawn_audience(dice, for_both);
        let condition = drawn_condition(dice, &form, &form.seen_by(audience, form.fields.len()));

        let field = form.add(kind)?;
        let field = form.fields[field].clone();
        form.keep_to(&field, audience)?;
        form.show_when(&field, &written(condition))?;
    }

    let target = form.target.clone();
    let audience = drawn_audience(dice, for_both);
    let condition = drawn_condition(dice, &form, &form.seen_by(audience, form.fields.len()));
    form.keep_to(&target, audience)?;
    form.show_when(&target, &written(condition))?;

    if dice.roll(2) == 0 {
        let index = 3 + dice.roll(4);
        let held = form.fields.get(index).unwrap_or(&target).clone();
        // A section for the reviewers would keep to them a field that nodes for everyone
        // depend on.
        let audience = match form.audience(&held) {
            Audience::Reviewers => drawn_audience(dice, for_both),
            Audience::Everyone => Audience::Everyone,
        };
        let condition = drawn_condition(dice, &form, &form.seen_by(audience, index));

        form.section_for(audience, &held, condition)?;
    }

    Ok(form)
}

/// A node as answers are held against it.
struct Step<'a> {
    id: &'a NodeId,
    parent: Option<&'a NodeId>,
    audience: Audience,
    condition: Option<Resolved>,
    /// What can be answered to it, as far as the rules of a drawn form can tell.
    answers: Vec<Value>,
}

impl<'a> Step<'a> {
    /// The nodes and what they hold, in the order of the schema.
    fn all(schema: &'a Schema) -> Vec<Step<'a>> {
        fn collect<'a>(schema: &'a Schema, nodes: &'a [Node], parent: Option<&'a NodeId>, steps: &mut Vec<Step<'a>>) {
            for node in nodes {
                let scope = schema.condition_scope(&node.id).expect("the node exists");
                let resolved = |condition: &Condition| condition.check(&scope).expect("the condition lacks nothing");

                steps.push(Step {
                    id: &node.id,
                    parent,
                    audience: node.attributes.audience,
                    condition: node.attributes.condition.as_ref().map(resolved),
                    answers: answers(&node.attributes.kind),
                });
                collect(schema, &node.children, Some(&node.id), steps);
            }
        }

        let mut steps = Vec::new();
        collect(schema, schema.nodes(), None, &mut steps);

        steps
    }

    /// What can be answered to it by the time a node for the audience is shown or not: nothing
    /// yet to a field for the reviewers when the applicant is the one answering.
    fn answers_seen_by(&self, audience: Audience) -> &[Value] {
        match (audience, self.audience) {
            (Audience::Everyone, Audience::Reviewers) => &[],
            _ => &self.answers,
        }
    }
}

fn answers(kind: &NodeKind) -> Vec<Value> {
    match kind {
        NodeKind::Integer { positive, min, max, .. } => {
            let allowed = ANSWERS.into_iter().filter(|answer| {
                let is_positive = !positive || *answer >= 0;
                let is_within = min.is_none_or(|min| *answer >= min) && max.is_none_or(|max| *answer <= max);

                is_positive && is_within
            });

            allowed.map(|answer| Value::Number(answer as f64)).collect()
        }
        NodeKind::Choice { .. } => {
            let options = kind.inline_options().expect("the choice lists its options");

            options
                .iter()
                .map(|item| Value::Choice(item.option.id.clone()))
                .collect()
        }
        NodeKind::Text { .. } => vec![Value::Text("Answer".to_owned())],
        _ => Vec::new(),
    }
}

/// Whether the last of the nodes is shown once each is answered what was picked for it, the
/// first of its answers being none, were it shown when the condition holds. A node that is not
/// shown has no answer, and the condition of one that is never shown counts as one that holds.
fn is_shown(steps: &[Step<'_>], picked: &[usize], never_shown: &HashSet<&NodeId>, condition: &Resolved) -> bool {
    let audience = steps[steps.len() - 1].audience;
    let mut shown = HashSet::new();
    let mut values = HashMap::new();
    let mut is_shown = false;

    for (index, (step, picked)) in steps.iter().zip(picked).enumerate() {
        let condition = match index == steps.len() - 1 {
            true => Some(condition),
            false => step.condition.as_ref().filter(|_| !never_shown.contains(step.id)),
        };
        let is_held_shown = step.parent.is_none_or(|parent| shown.contains(parent));

        is_shown = is_held_shown && condition.is_none_or(|condition| condition.holds(&values));

        if is_shown {
            shown.insert(step.id);

            let answers = step.answers_seen_by(audience);

            if let Some(answer) = picked.checked_sub(1).and_then(|picked| answers.get(picked)) {
                values.insert(step.id.clone(), answer.clone());
            }
        }
    }

    is_shown
}

/// Whether any answers get the last of the nodes shown, were it shown when the condition
/// holds, all of those its audience can count on being tried.
fn can_be_shown(steps: &[Step<'_>], never_shown: &HashSet<&NodeId>, condition: &Resolved) -> bool {
    let audience = steps[steps.len() - 1].audience;
    let mut picked = vec![0; steps.len()];

    loop {
        if is_shown(steps, &picked, never_shown, condition) {
            return true;
        }

        let left = |index: &usize| picked[*index] < steps[*index].answers_seen_by(audience).len();
        let Some(next) = (0..steps.len()).find(left) else {
            return false;
        };

        picked[next] += 1;
        picked[..next].fill(0);
    }
}

/// The place of a condition that never holds, in that of its node.
type Told<'a> = (&'a NodeId, Vec<usize>);

/// The nodes that no answers get shown, and all that never holds: their conditions, and the
/// rules that an `or` of the others never holds by.
fn told_by_trying<'a>(steps: &[Step<'a>]) -> (HashSet<&'a NodeId>, HashSet<Told<'a>>) {
    let mut never_shown = HashSet::new();
    let mut told = HashSet::new();

    for (index, step) in steps.iter().enumerate() {
        let Some(condition) = &step.condition else {
            continue;
        };
        let ahead = &steps[..=index];

        if !can_be_shown(ahead, &never_shown, condition) {
            never_shown.insert(step.id);
            told.insert((step.id, Vec::new()));
        } else if let Resolved::Any(rules) = condition {
            // The node is shown for a rule of its `or` when it is with that rule alone.
            let dead_ends = (0..)
                .zip(rules)
                .filter(|(_, rule)| !can_be_shown(ahead, &never_shown, rule));

            told.extend(dead_ends.map(|(place, _)| (step.id, vec![place])));
        }
    }

    (never_shown, told)
}

#[test]
fn a_condition_is_told_just_when_no_answers_get_it_to_hold() -> Result<(), SchemaError> {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let (mut looked_at, mut never_shown_in_all, mut dead_ends_in_all) = (0, 0, 0);

    for round in 0..300 {
        let form = drawn_form(&mut dice, false)?;
        let steps = Step::all(&form.schema);
        let (never_shown, told) = told_by_trying(&steps);

        let found = form.schema.never_holding(now());
        let found: HashSet<(&NodeId, Vec<usize>)> =
            found.iter().map(|found| (&found.node, found.place.clone())).collect();

        assert_eq!(found, told, "round {round}: {}", json!(form.schema));

        looked_at += steps.iter().filter(|step| step.condition.is_some()).count();
        never_shown_in_all += never_shown.len();
        dead_ends_in_all += told.len() - never_shown.len();
    }

    // Each happens often enough for the forms to tell one from the other.
    let shown_in_all = looked_at - never_shown_in_all;

    assert!(
        never_shown_in_all > 100 && dead_ends_in_all > 100 && shown_in_all > 100,
        "{never_shown_in_all} never shown and {dead_ends_in_all} dead ends of {looked_at}"
    );

    Ok(())
}

#[test]
fn a_node_is_told_by_the_answers_its_audience_can_count_on() -> Result<(), SchemaError> {
    let mut dice = Dice(0xC2B2_AE3D_27D4_EB4F);
    // Who each node with a condition is for, and whether it can be shown.
    let mut outcomes = Vec::new();
    let mut held_to_everyone = 0;

    for round in 0..300 {
        let form = drawn_form(&mut dice, true)?;
        let steps = Step::all(&form.schema);
        let (never_shown, told) = told_by_trying(&steps);

        let found = form.schema.never_holding(now());
        let places: HashSet<Told<'_>> = found.iter().map(|found| (&found.node, found.place.clone())).collect();

        assert_eq!(places, told, "round {round}: {}", json!(form.schema));

        // What keeps a node for everyone from holding is never down to a node for the reviewers.
        for NeverHolds {
            node, contradictions, ..
        } in &found
        {
            for contradiction in contradictions {
                let Column::Node(source) = &contradiction.column;
                let others = contradiction.others.iter().map(|other| &other.node);
                let is_for_everyone = |id: &NodeId| form.audience(id) == Audience::Everyone;

                match form.audience(node) {
                    Audience::Everyone => assert!(
                        iter::once(source).chain(others).all(is_for_everyone),
                        "round {round}: {}",
                        json!(form.schema)
                    ),
                    Audience::Reviewers => held_to_everyone += usize::from(is_for_everyone(source)),
                }
            }
        }

        let conditioned = steps.iter().filter(|step| step.condition.is_some());
        outcomes.extend(conditioned.map(|step| (step.audience, !never_shown.contains(step.id))));
    }

    // Each happens often enough to either audience for the forms to tell one from the other.
    let count = |outcome| outcomes.iter().filter(|drawn| **drawn == outcome).count();

    for audience in [Audience::Everyone, Audience::Reviewers] {
        let (shown, never_shown) = (count((audience, true)), count((audience, false)));

        assert!(
            shown > 100 && never_shown > 30,
            "{shown} shown and {never_shown} never shown for {audience:?}"
        );
    }

    assert!(held_to_everyone > 30, "{held_to_everyone} held to a field for everyone");

    Ok(())
}

#[test]
fn only_so_many_ways_not_to_hold_are_told() -> Result<(), SchemaError> {
    let mut form = Form::of([bounded(false, Some(1), Some(3))])?;
    let number = form.column(0);

    // Each can be shown, but never the three of them.
    let shown = (1..=3)
        .map(|other| {
            let rules = iter::once(json!("or")).chain((0..12).map(|_| json!(["!=", number, other])));

            form.shown_when(text(), rules.collect())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let all_shown = all(shown
        .iter()
        .map(|field| json!(["present?", form.column(*field)]))
        .collect());
    let target = form.target.clone();
    form.show_when(&target, &all_shown)?;

    let told = form.schema.never_holding(now());

    assert_eq!(told.len(), 1);
    assert_eq!(told[0].contradictions.len(), 20);

    Ok(())
}
