use app::models::schema::condition::{Comparison, Possible, Predicate};
use app::models::schema::{ChoiceOption, ChoiceOptions, NodeKind, NoticeLevel, OptionId};
use laravel::str::Uuid;
use laravel::time::civil::{self, date};
use serde_json::json;

use Comparison::{Eq, Gt, GtEq, Lt, LtEq, NotEq};

/// The moment the fields are answered at: a date in the past is one up to its day.
fn now() -> civil::DateTime {
    date(2026, 5, 10).at(14, 30, 45, 0)
}

/// Whether a field of the kind can be all that the predicates have it be at once.
fn hold_together(kind: &NodeKind, predicates: &[Predicate]) -> bool {
    let possible = Possible::of(kind, now()).expect("the kind is one of a field");

    !predicates.iter().fold(possible, Possible::narrow).is_empty()
}

/// Whether it could, were it not for the limits of the field.
fn hold_together_without_limits(kind: &NodeKind, predicates: &[Predicate]) -> bool {
    let possible = Possible::unlimited(kind).expect("the kind is one of a field");

    !predicates.iter().fold(possible, Possible::narrow).is_empty()
}

fn number(comparison: Comparison, to: f64) -> Predicate {
    Predicate::Number(comparison, to)
}

fn day(comparison: Comparison, to: civil::Date) -> Predicate {
    Predicate::Date(comparison, to)
}

fn moment(comparison: Comparison, to: civil::DateTime) -> Predicate {
    Predicate::DateTime(comparison, to)
}

fn option(id: &str) -> OptionId {
    serde_json::from_value(json!(id)).expect("an id is written as a text")
}

fn options(ids: &[&str]) -> Vec<OptionId> {
    ids.iter().copied().map(option).collect()
}

fn integer(positive: bool, min: Option<i64>, max: Option<i64>) -> NodeKind {
    NodeKind::Integer {
        required: false,
        positive,
        min,
        max,
        unit: None,
    }
}

fn float(positive: bool, min: Option<f64>, max: Option<f64>) -> NodeKind {
    NodeKind::Float {
        required: false,
        positive,
        min,
        max,
        unit: None,
    }
}

fn day_field(past: bool, min: Option<civil::Date>, max: Option<civil::Date>) -> NodeKind {
    NodeKind::Date {
        required: false,
        past,
        min,
        max,
    }
}

fn moment_field(past: bool) -> NodeKind {
    NodeKind::DateTime {
        required: false,
        past,
        min: None,
        max: None,
    }
}

fn text() -> NodeKind {
    NodeKind::Text {
        required: false,
        max_length: None,
    }
}

/// The options a choice lists itself, by their ids.
fn listed(ids: &[&str]) -> ChoiceOptions {
    let items = ids.iter().map(|id| ChoiceOption {
        id: option(id),
        label: id.to_uppercase(),
        value: None,
    });

    ChoiceOptions::Inline { items: items.collect() }
}

fn in_a_set() -> ChoiceOptions {
    ChoiceOptions::OptionSet {
        option_set_id: Uuid::from_bytes([7; 16]),
        version: 1,
        fills: Vec::new(),
    }
}

fn choice(options: ChoiceOptions) -> NodeKind {
    NodeKind::Choice {
        required: false,
        options,
    }
}

fn choice_list(options: ChoiceOptions) -> NodeKind {
    NodeKind::ChoiceList {
        required: false,
        options,
    }
}

#[test]
fn only_a_field_can_be_anything() {
    let fields = [
        text(),
        integer(false, None, None),
        float(false, None, None),
        day_field(false, None, None),
        moment_field(false),
        NodeKind::Boolean { required: false },
        choice(listed(&["a"])),
        choice_list(in_a_set()),
    ];

    for kind in &fields {
        assert!(hold_together(kind, &[]), "{kind:?}");
        assert!(hold_together(kind, &[Predicate::Blank]), "{kind:?}");
        assert!(hold_together(kind, &[Predicate::Present]), "{kind:?}");
    }

    for kind in [
        NodeKind::Section,
        NodeKind::Repetition,
        NodeKind::Notice {
            level: NoticeLevel::Info,
        },
    ] {
        assert_eq!(Possible::of(&kind, now()), None);
        assert_eq!(Possible::unlimited(&kind), None);
    }
}

#[test]
fn a_field_is_not_both_blank_and_answered() {
    let age = integer(false, None, None);

    assert!(hold_together(&age, &[Predicate::Blank, Predicate::Blank]));
    assert!(!hold_together(&age, &[Predicate::Blank, Predicate::Present]));
    assert!(!hold_together(&age, &[Predicate::Present, Predicate::Blank]));

    // Whatever else is asked of a field is asked of its answer, the negative ones too.
    assert!(!hold_together(&age, &[Predicate::Blank, number(NotEq, 3.0)]));
    assert!(!hold_together(&age, &[number(Gt, 3.0), Predicate::Blank]));
    assert!(!hold_together(&text(), &[Predicate::Present, Predicate::Blank]));
}

#[test]
fn a_required_field_can_be_blank() {
    let name = NodeKind::Text {
        required: true,
        max_length: None,
    };

    assert!(hold_together(&name, &[Predicate::Blank]));
}

#[test]
fn a_number_is_within_what_its_comparisons_leave() {
    let age = integer(false, None, None);

    assert!(hold_together(&age, &[number(GtEq, 18.0), number(Lt, 65.0)]));
    assert!(!hold_together(&age, &[number(GtEq, 18.0), number(Lt, 10.0)]));
    assert!(!hold_together(&age, &[number(Eq, 2.0), number(Eq, 3.0)]));
    assert!(hold_together(&age, &[number(GtEq, 5.0), number(LtEq, 5.0)]));
    assert!(!hold_together(&age, &[number(Gt, 5.0), number(LtEq, 5.0)]));
    assert!(!hold_together(&age, &[number(GtEq, 5.0), number(Lt, 5.0)]));
}

#[test]
fn a_number_that_is_not_another_is_on_either_side_of_it() {
    let age = integer(false, None, None);

    assert!(hold_together(&age, &[number(NotEq, 5.0), number(GtEq, 5.0)]));
    assert!(hold_together(&age, &[number(NotEq, 5.0), number(LtEq, 5.0)]));
    assert!(!hold_together(
        &age,
        &[number(NotEq, 5.0), number(GtEq, 5.0), number(LtEq, 5.0)]
    ));
    assert!(!hold_together(
        &age,
        &[
            number(GtEq, 5.0),
            number(LtEq, 6.0),
            number(NotEq, 5.0),
            number(NotEq, 6.0)
        ]
    ));
    assert!(hold_together(
        &age,
        &[
            number(GtEq, 5.0),
            number(LtEq, 7.0),
            number(NotEq, 5.0),
            number(NotEq, 7.0)
        ]
    ));
}

#[test]
fn an_integer_has_none_between_two_that_follow_each_other() {
    let integer = integer(false, None, None);
    let decimal = float(false, None, None);
    let between = [number(Gt, 2.0), number(Lt, 3.0)];

    assert!(!hold_together(&integer, &between));
    assert!(hold_together(&decimal, &between));

    // A decimal number keeps three decimals, and has none between two that follow each other either.
    assert!(hold_together(&decimal, &[number(Gt, 2.0), number(Lt, 2.002)]));
    assert!(!hold_together(&decimal, &[number(Gt, 2.0), number(Lt, 2.001)]));
    assert!(!hold_together(&decimal, &[number(Gt, -0.001), number(Lt, 0.0)]));
}

#[test]
fn an_integer_is_compared_to_a_number_with_decimals_as_to_those_around_it() {
    let age = integer(false, None, None);

    assert!(!hold_together(&age, &[number(Eq, 2.5)]));
    assert!(hold_together(
        &age,
        &[number(NotEq, 2.5), number(GtEq, 2.0), number(LtEq, 2.0)]
    ));
    assert!(hold_together(&age, &[number(Gt, 2.5), number(LtEq, 3.0)]));
    assert!(!hold_together(&age, &[number(Gt, 2.5), number(Lt, 3.0)]));
    assert!(hold_together(&age, &[number(Lt, 2.5), number(GtEq, 2.0)]));
    assert!(!hold_together(&age, &[number(Lt, 2.5), number(Gt, 2.0)]));
    assert!(!hold_together(&age, &[number(GtEq, 2.5), number(LtEq, 2.5)]));
    assert!(hold_together(&age, &[number(Gt, -2.5), number(Lt, -1.5)]));
    assert!(!hold_together(&age, &[number(Gt, -2.5), number(Lt, -2.0)]));
}

#[test]
fn a_large_whole_number_is_one_an_integer_can_be() {
    let siret = 82_345_678_901_235.0;
    let kind = integer(false, None, None);

    assert!(hold_together(&kind, &[number(Eq, siret)]));
    assert!(hold_together(&kind, &[number(GtEq, siret), number(LtEq, siret)]));
    assert!(!hold_together(&kind, &[number(Eq, siret), number(NotEq, siret)]));
}

#[test]
fn a_field_is_not_what_no_answer_can_be() {
    let most = NodeKind::MAX_SAFE_INTEGER as f64;

    for kind in [integer(false, None, None), float(false, None, None)] {
        assert!(hold_together(&kind, &[number(GtEq, most)]));
        assert!(!hold_together(&kind, &[number(Gt, most)]));
        assert!(!hold_together(&kind, &[number(Lt, -most)]));
    }

    let kind = day_field(false, None, None);
    assert!(!hold_together(&kind, &[day(Lt, date(1, 1, 1))]));

    let kind = moment_field(false);
    assert!(!hold_together(&kind, &[moment(Lt, date(1, 1, 1).at(0, 0, 0, 0))]));
}

#[test]
fn a_number_keeps_to_its_bounds() {
    let age = integer(false, Some(0), Some(5));
    let rate = float(false, Some(0.5), Some(1.5));

    assert!(hold_together(&age, &[number(GtEq, 5.0)]));
    assert!(!hold_together(&age, &[number(Gt, 5.0)]));
    assert!(hold_together(&age, &[number(LtEq, 0.0)]));
    assert!(!hold_together(&age, &[number(Lt, 0.0)]));
    assert!(!hold_together(&age, &[number(Eq, 6.0)]));

    assert!(hold_together(&rate, &[number(LtEq, 0.5)]));
    assert!(!hold_together(&rate, &[number(Lt, 0.5)]));
    assert!(hold_together(&rate, &[number(GtEq, 1.5)]));
    assert!(!hold_together(&rate, &[number(GtEq, 1.501)]));

    assert!(hold_together_without_limits(&age, &[number(Gt, 5.0)]));
    assert!(hold_together_without_limits(&rate, &[number(Lt, 0.5)]));
    assert!(!hold_together_without_limits(&age, &[number(Gt, 5.0), number(Lt, 5.0)]));
}

#[test]
fn a_number_that_has_to_be_positive_is_zero_at_least() {
    let integer = integer(true, None, None);
    let decimal = float(true, None, Some(10.0));

    for kind in [&integer, &decimal] {
        assert!(hold_together(kind, &[number(LtEq, 0.0)]));
        assert!(!hold_together(kind, &[number(Lt, 0.0)]));
        assert!(!hold_together(kind, &[number(Eq, -1.0)]));
        assert!(hold_together_without_limits(kind, &[number(Lt, 0.0)]));
    }

    // The largest number a field takes still counts in thousandths.
    let largest = NodeKind::MAX_SAFE_INTEGER as f64;

    assert!(hold_together(&float(true, None, None), &[number(GtEq, largest)]));
    assert!(!hold_together(
        &float(true, None, None),
        &[number(Gt, largest), number(Lt, largest)]
    ));
}

#[test]
fn a_date_is_within_what_its_comparisons_leave() {
    let birth = day_field(false, None, None);
    let tenth = date(2024, 5, 10);
    let eleventh = date(2024, 5, 11);

    assert!(hold_together(&birth, &[day(GtEq, tenth), day(Lt, eleventh)]));
    assert!(!hold_together(&birth, &[day(Gt, tenth), day(Lt, eleventh)]));
    assert!(!hold_together(&birth, &[day(Eq, tenth), day(Eq, eleventh)]));
    assert!(!hold_together(&birth, &[day(GtEq, eleventh), day(LtEq, tenth)]));

    // No date comes before the first of them, or after the last.
    assert!(!hold_together(&birth, &[day(Lt, date(1, 1, 1))]));
    assert!(!hold_together(&birth, &[day(Gt, civil::Date::MAX)]));
    assert!(hold_together(&birth, &[day(LtEq, date(1, 1, 1))]));
}

#[test]
fn a_date_keeps_to_its_bounds() {
    let stay = day_field(false, Some(date(2024, 1, 1)), Some(date(2024, 12, 31)));

    assert!(hold_together(&stay, &[day(LtEq, date(2024, 1, 1))]));
    assert!(!hold_together(&stay, &[day(Lt, date(2024, 1, 1))]));
    assert!(!hold_together(&stay, &[day(Gt, date(2024, 12, 31))]));
    assert!(hold_together_without_limits(&stay, &[day(Gt, date(2024, 12, 31))]));
}

#[test]
fn a_date_that_has_to_be_in_the_past_is_today_at_most() {
    let birth = day_field(true, None, None);
    let today = now().date();
    let tomorrow = date(2026, 5, 11);

    assert!(hold_together(&birth, &[day(Eq, today)]));
    assert!(hold_together(&birth, &[day(Lt, tomorrow)]));
    assert!(!hold_together(&birth, &[day(Gt, today)]));
    assert!(!hold_together(&birth, &[day(GtEq, tomorrow)]));
    assert!(hold_together_without_limits(&birth, &[day(GtEq, tomorrow)]));

    // One that only starts tomorrow has no answer yet, and can still be left blank.
    let not_yet = day_field(true, Some(tomorrow), None);

    assert!(hold_together(&not_yet, &[Predicate::Blank]));
    assert!(!hold_together(&not_yet, &[Predicate::Present]));
}

#[test]
fn a_moment_is_told_to_the_minute() {
    let anytime = moment_field(false);
    let half_past = date(2026, 5, 10).at(14, 30, 0, 0);
    let a_minute_later = date(2026, 5, 10).at(14, 31, 0, 0);

    assert!(!hold_together(
        &anytime,
        &[moment(Gt, half_past), moment(Lt, a_minute_later)]
    ));
    assert!(hold_together(
        &anytime,
        &[moment(GtEq, half_past), moment(Lt, a_minute_later)]
    ));

    // It is 14:30 and 45 seconds: the minute that has begun is in the past, and the next is not.
    let before = moment_field(true);

    assert!(hold_together(&before, &[moment(GtEq, half_past)]));
    assert!(!hold_together(&before, &[moment(Gt, half_past)]));
    assert!(!hold_together(&before, &[moment(Eq, a_minute_later)]));
    assert!(hold_together_without_limits(&before, &[moment(Eq, a_minute_later)]));
}

#[test]
fn a_boolean_is_one_or_the_other() {
    let agreed = NodeKind::Boolean { required: false };

    assert!(hold_together(
        &agreed,
        &[Predicate::Boolean(true), Predicate::Boolean(true)]
    ));
    assert!(!hold_together(
        &agreed,
        &[Predicate::Boolean(true), Predicate::Boolean(false)]
    ));
}

#[test]
fn a_choice_is_one_of_the_options_it_lists() {
    let colour = choice(listed(&["a", "b", "c"]));
    let one_of = |ids: &[&str]| Predicate::OneOf(options(ids));
    let none_of = |ids: &[&str]| Predicate::NoneOf(options(ids));

    assert!(!hold_together(&colour, &[one_of(&["a"]), one_of(&["b"])]));
    assert!(hold_together(&colour, &[one_of(&["a", "b"]), one_of(&["b", "c"])]));
    assert!(hold_together(&colour, &[one_of(&["a", "b"]), none_of(&["a"])]));
    assert!(!hold_together(&colour, &[one_of(&["a", "b"]), none_of(&["a", "b"])]));
    assert!(hold_together(&colour, &[none_of(&["a", "b"])]));
    assert!(!hold_together(&colour, &[none_of(&["a"]), none_of(&["b", "c"])]));
}

#[test]
fn an_option_set_has_more_options_than_the_rules_name() {
    let town = choice(in_a_set());
    let one_of = |ids: &[&str]| Predicate::OneOf(options(ids));
    let none_of = |ids: &[&str]| Predicate::NoneOf(options(ids));

    assert!(hold_together(&town, &[none_of(&["a", "b"]), none_of(&["c"])]));
    assert!(!hold_together(&town, &[one_of(&["a"]), one_of(&["b"])]));
    assert!(!hold_together(&town, &[none_of(&["a"]), one_of(&["a"])]));
    assert!(hold_together(&town, &[none_of(&["a"]), one_of(&["a", "b"])]));
}

#[test]
fn several_options_are_picked_from_those_that_are_left() {
    let colours = choice_list(listed(&["a", "b"]));
    let includes = |id: &str| Predicate::Includes(option(id));
    let excludes = |id: &str| Predicate::Excludes(option(id));

    assert!(hold_together(&colours, &[includes("a"), includes("b")]));
    assert!(hold_together(&colours, &[includes("a"), excludes("b")]));
    assert!(!hold_together(&colours, &[includes("a"), excludes("a")]));
    assert!(!hold_together(&colours, &[excludes("a"), includes("a")]));

    // An answer that has none of the options is no answer.
    assert!(!hold_together(&colours, &[excludes("a"), excludes("b")]));

    let towns = choice_list(in_a_set());

    assert!(hold_together(&towns, &[excludes("a"), excludes("b")]));
    assert!(!hold_together(&towns, &[excludes("a"), includes("a")]));
}

#[test]
fn a_predicate_holds_of_no_answer_of_another_type() {
    let agreed = NodeKind::Boolean { required: false };

    assert!(!hold_together(&agreed, &[number(Gt, 3.0)]));
    assert!(!hold_together(&text(), &[Predicate::Boolean(true)]));
    assert!(!hold_together(
        &integer(false, None, None),
        &[day(Eq, date(2024, 5, 10))]
    ));
}
