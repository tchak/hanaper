use app::models::schema::{
    Audience, ChoiceOption, ChoiceOptions, Node, NodeAttributes, NodeId, NodeKind, OptionId, SchemaError, Unit,
};
use app::models::{Answer, Schema, Shown};
use laravel::lang;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde::Deserialize;

use crate::support;

use support::{blank, first};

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

fn text() -> NodeKind {
    NodeKind::Text {
        required: false,
        max_length: None,
    }
}

fn integer(unit: Option<Unit>) -> NodeKind {
    NodeKind::Integer {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit,
    }
}

fn float(unit: Option<Unit>) -> NodeKind {
    NodeKind::Float {
        required: false,
        positive: false,
        min: None,
        max: None,
        unit,
    }
}

fn options() -> ChoiceOptions {
    ChoiceOptions::inline([option("Red"), option("Blue")])
}

fn option(label: &str) -> ChoiceOption {
    ChoiceOption {
        id: OptionId::default(),
        label: label.to_owned(),
        value: None,
    }
}

/// An option as an answer keeps it, with the id the schema gave it.
fn picked(id: &str, label: &str) -> ChoiceOption {
    ChoiceOption {
        id: OptionId::from(id.to_owned()),
        label: label.to_owned(),
        value: None,
    }
}

/// A form with a node of each of the kinds, all of them published.
fn nodes(kinds: Vec<NodeKind>) -> Result<(Schema, Vec<NodeId>), SchemaError> {
    let mut schema = blank();
    let mut ids = Vec::new();

    for (index, kind) in kinds.into_iter().enumerate() {
        ids.push(schema.add_node(labelled(&format!("Field {index}"), kind), first())?);
    }
    schema.record_first_units();

    Ok((schema, ids))
}

fn node<'a>(schema: &'a Schema, id: &NodeId) -> &'a Node {
    schema.node(id).expect("the node exists")
}

#[test]
fn an_answer_is_shown_in_the_type_its_node_has_come_to_have() -> Result<(), SchemaError> {
    let kinds = vec![
        text(),
        NodeKind::TextLong {
            required: false,
            max_length: None,
        },
        integer(None),
        float(None),
        NodeKind::Date {
            required: false,
            past: false,
            min: None,
            max: None,
        },
        NodeKind::DateTime {
            required: false,
            past: false,
            min: None,
            max: None,
        },
        NodeKind::Choice {
            required: false,
            options: options(),
        },
        NodeKind::ChoiceList {
            required: false,
            options: options(),
        },
    ];
    let (schema, ids) = nodes(kinds)?;
    let [text, text_long, integer, float, date_only, moment, choice, choice_list] =
        ids.iter().map(|id| node(&schema, id)).collect::<Vec<_>>()[..]
    else {
        unreachable!("a node of each kind");
    };

    let written = Answer::TextLong {
        value: Some("A line".to_owned()),
    };
    assert_eq!(written.shown_as(text), Some(Shown::Text("A line".to_owned())));
    assert_eq!(written.shown_as(text_long), Some(Shown::Text("A line".to_owned())));

    let twelve = Answer::Integer {
        unit: None,
        value: Some(12),
    };
    assert_eq!(twelve.shown_as(float), Some(Shown::Float(12.0)));
    assert_eq!(twelve.shown_as(text), Some(Shown::Text("12".to_owned())));

    // A cast that loses something loses it only as long as it is shown.
    let half = Answer::Float {
        unit: None,
        value: Some(12.5),
    };
    assert_eq!(half.shown_as(integer), Some(Shown::Integer(13)));
    assert_eq!(half.shown_as(text), Some(Shown::Text("12.5".to_owned())));

    let day = Answer::Date {
        value: Some(date(2024, 5, 10)),
    };
    assert_eq!(
        day.shown_as(moment),
        Some(Shown::DateTime(date(2024, 5, 10).at(0, 0, 0, 0)))
    );
    assert_eq!(day.shown_as(text), Some(Shown::Text("10 May 2024".to_owned())));

    let morning = Answer::DateTime {
        value: Some(date(2024, 9, 5).at(9, 5, 0, 0)),
    };
    assert_eq!(morning.shown_as(date_only), Some(Shown::Date(date(2024, 9, 5))));
    assert_eq!(
        morning.shown_as(text),
        Some(Shown::Text("5 Sept 2024, 09:05".to_owned()))
    );

    let yes = Answer::Boolean { value: Some(true) };
    assert_eq!(yes.shown_as(text), Some(Shown::Text("Yes".to_owned())));

    // A choice keeps the label it was picked with, whatever the node calls its option by now.
    let red = Answer::Choice {
        value: Some(picked("b3k9", "Crimson")),
    };
    assert_eq!(red.shown_as(choice), Some(Shown::Choice(picked("b3k9", "Crimson"))));
    assert_eq!(
        red.shown_as(choice_list),
        Some(Shown::ChoiceList(vec![picked("b3k9", "Crimson")]))
    );
    assert_eq!(red.shown_as(text), Some(Shown::Text("Crimson".to_owned())));

    let both = Answer::ChoiceList {
        value: Some(vec![picked("b3k9", "Red"), picked("dzvh", "Blue")]),
    };
    assert_eq!(both.shown_as(choice), Some(Shown::Choice(picked("b3k9", "Red"))));
    assert_eq!(both.shown_as(text), Some(Shown::Text("Red, Blue".to_owned())));

    Ok(())
}

#[test]
fn a_number_is_counted_in_the_unit_of_its_node() -> Result<(), SchemaError> {
    let (schema, ids) = nodes(vec![integer(Some(Unit::Centimetre)), float(Some(Unit::Metre))])?;
    let centimetres = node(&schema, &ids[0]);
    let metres = node(&schema, &ids[1]);

    let two_metres = Answer::Integer {
        unit: Some(Unit::Metre),
        value: Some(2),
    };
    assert_eq!(two_metres.shown_as(centimetres), Some(Shown::Integer(200)));

    // Counted exactly, where 0.07 × 100 is not quite 7.
    let seven_centimetres = Answer::Float {
        unit: Some(Unit::Metre),
        value: Some(0.07),
    };
    assert_eq!(seven_centimetres.shown_as(centimetres), Some(Shown::Integer(7)));

    let seven_centimetres = Answer::Integer {
        unit: Some(Unit::Centimetre),
        value: Some(7),
    };
    assert_eq!(seven_centimetres.shown_as(metres), Some(Shown::Float(0.07)));

    // Rounded once: to 0.5 first, it would be a whole tonne.
    let (schema, ids) = nodes(vec![integer(Some(Unit::Tonne))])?;
    let under_half = Answer::Integer {
        unit: Some(Unit::Gram),
        value: Some(499_600),
    };
    assert_eq!(under_half.shown_as(node(&schema, &ids[0])), Some(Shown::Integer(0)));

    Ok(())
}

#[test]
fn a_number_written_without_a_unit_is_counted_in_the_first_its_node_was_published_with() -> Result<(), SchemaError> {
    let (mut schema, ids) = nodes(vec![integer(None)])?;
    let distance = &ids[0];
    let three = Answer::Integer {
        unit: None,
        value: Some(3),
    };
    assert_eq!(three.shown_as(node(&schema, distance)), Some(Shown::Integer(3)));

    // Given a unit, the number was counted in it all along, and keeps being once it has another.
    let published = schema.clone();
    schema.update_node(
        distance,
        labelled("Distance", integer(Some(Unit::Kilometre))),
        Some(&published),
    )?;
    schema.record_first_units();
    assert_eq!(three.shown_as(node(&schema, distance)), Some(Shown::Integer(3)));

    let published = schema.clone();
    schema.update_node(
        distance,
        labelled("Distance", integer(Some(Unit::Metre))),
        Some(&published),
    )?;
    schema.record_first_units();
    assert_eq!(three.shown_as(node(&schema, distance)), Some(Shown::Integer(3000)));

    // As a text, it is written in its first unit too.
    let published = schema.clone();
    schema.update_node(distance, labelled("Distance", text()), Some(&published))?;
    assert_eq!(
        three.shown_as(node(&schema, distance)),
        Some(Shown::Text("3\u{a0}km".to_owned()))
    );

    Ok(())
}

#[test]
fn a_number_shown_as_a_text_is_written_with_its_unit() -> Result<(), SchemaError> {
    let (schema, ids) = nodes(vec![text()])?;
    let text = node(&schema, &ids[0]);
    let written = |unit: Option<Unit>, value: f64| {
        Answer::Float {
            unit,
            value: Some(value),
        }
        .shown_as(text)
    };
    let shown = |text: &str| Some(Shown::Text(text.to_owned()));

    assert_eq!(written(None, -1234567.125), shown("-1,234,567.125"));
    assert_eq!(written(Some(Unit::Kilometre), 12000.5), shown("12,000.5\u{a0}km"));
    assert_eq!(written(Some(Unit::SquareMetre), 80.0), shown("80\u{a0}m²"));
    assert_eq!(written(Some(Unit::Hour), 1.0), shown("1 hour"));
    assert_eq!(written(Some(Unit::Hour), 3.5), shown("3.5 hours"));
    assert_eq!(written(Some(Unit::Percent), 12.5), shown("12.5%"));

    Ok(())
}

#[test]
fn nothing_is_shown_of_a_cleared_answer_or_of_one_its_node_cant_show() -> Result<(), SchemaError> {
    let mut schema = blank();
    let name = schema.add_node(labelled("Name", text()), first())?;
    let section = schema.add_node(labelled("Section", NodeKind::Section), first())?;
    let born = schema.add_node(
        labelled(
            "Born",
            NodeKind::Date {
                required: false,
                past: false,
                min: None,
                max: None,
            },
        ),
        first(),
    )?;

    assert_eq!(Answer::Text { value: None }.shown_as(node(&schema, &name)), None);

    let twelve = Answer::Integer {
        unit: None,
        value: Some(12),
    };
    assert_eq!(twelve.shown_as(node(&schema, &born)), None);
    assert_eq!(twelve.shown_as(node(&schema, &section)), None);

    Ok(())
}

#[test]
fn nothing_is_shown_of_a_number_too_large_to_count() -> Result<(), SchemaError> {
    let (schema, ids) = nodes(vec![float(None), integer(Some(Unit::Metre))])?;
    let beyond = Answer::Float {
        unit: Some(Unit::Kilometre),
        value: Some(1e300),
    };

    assert_eq!(beyond.shown_as(node(&schema, &ids[0])), None);
    assert_eq!(beyond.shown_as(node(&schema, &ids[1])), None);

    Ok(())
}

/// How an answer is written once the application is submitted, here and in the summary of its
/// answers.
#[derive(Deserialize)]
struct WrittenVectors {
    cases: Vec<WrittenCase>,
}

#[derive(Deserialize)]
struct WrittenCase {
    name: String,
    unit: Option<Unit>,
    shown: Option<Shown>,
    written: Option<String>,
}

#[laravel::test]
async fn an_answer_is_written_as_the_vectors_have_it(_app: Application) {
    let vectors: WrittenVectors =
        serde_json::from_str(include_str!("fixtures/written_answers.json")).expect("the vectors are well written");

    for case in vectors.cases {
        let written = case.shown.and_then(|shown| shown.written(case.unit));

        assert_eq!(written, case.written, "{}", case.name);
    }
}

/// A cast to text is an answer, which has to be the same for everyone who works on the application.
#[laravel::test]
async fn an_answer_is_written_in_the_language_of_its_reader_but_cast_in_the_source_one(_app: Application) {
    lang::set_locale("fr");

    let day = date(2024, 5, 10);
    let distance = Shown::Float(12000.5);
    let options = Shown::ChoiceList(vec![picked("a", "Red"), picked("b", "Green"), picked("c", "Blue")]);

    assert_eq!(Shown::Date(day).written(None).as_deref(), Some("10 mai 2024"));
    assert_eq!(
        distance.written(Some(Unit::Kilometre)).as_deref(),
        Some("12\u{202f}000,5\u{a0}km")
    );
    assert_eq!(options.written(None).as_deref(), Some("Red, Green et Blue"));

    let (schema, ids) = nodes(vec![text()]).expect("a form takes a text");
    let node = schema.node(&ids[0]).expect("the text is on the form");
    let cast = |answer: Answer| answer.shown_as(node);

    assert_eq!(
        cast(Answer::Date { value: Some(day) }),
        Some(Shown::Text("10 May 2024".to_owned()))
    );
    assert_eq!(
        cast(Answer::Float {
            unit: Some(Unit::Kilometre),
            value: Some(12000.5),
        }),
        Some(Shown::Text("12,000.5\u{a0}km".to_owned()))
    );
}
