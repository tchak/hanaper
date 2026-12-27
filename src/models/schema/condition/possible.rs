use std::collections::HashSet;
use std::slice;

use laravel::time::{ToSpan, civil};

use super::eval::{Comparison, Predicate};
use crate::models::schema::{ChoiceOptions, NodeKind, OptionId, Schema};

/// What the answer to a field can still be, as the rules of a condition each take from it: an
/// age starts as any number its field takes, `[">=", …, 18]` leaves those from 18 up, and a
/// further `["<", …, 10]` leaves none. Rules that leave a field neither an answer nor the lack
/// of one can't hold together.
///
/// Whatever a rule asks only takes from it, so the rules are gone through in any order.
#[derive(Clone, Debug, PartialEq)]
pub struct Possible {
    /// Whether the field can still go without an answer: left blank, or hidden. Any field can to
    /// begin with, even one that is required, which is blank until it is filled in.
    blank: bool,
    /// The answers it can still be given, when there are any left.
    answers: Option<Answers>,
}

#[derive(Clone, Debug, PartialEq)]
enum Answers {
    /// A text is there or not, and nothing more to a condition.
    Text,
    /// Numbers of so many decimals, counted in the smallest of them: an integer in ones, and a
    /// decimal number in thousandths.
    Numbers {
        decimals: usize,
        spans: Spans<i64>,
    },
    Dates(Spans<civil::Date>),
    /// Dates and times, to the minute.
    Moments(Spans<civil::DateTime>),
    Boolean {
        yes: bool,
        no: bool,
    },
    Choice(Options),
    /// As many options as apply, and one at least: those left to pick from, and those that
    /// have to be picked.
    Choices {
        left: Options,
        picked: HashSet<OptionId>,
    },
}

/// The options a choice can still be answered with. Those a choice lists itself are all there
/// are. Those of an option set are not the schema's to know, so a set is taken to have more
/// than the rules name: ruling options out of one never leaves it without any.
#[derive(Clone, Debug, PartialEq)]
enum Options {
    Only(HashSet<OptionId>),
    AllBut(HashSet<OptionId>),
}

/// The answers that are left of those that come in an order, as the stretches of it they make
/// up, each from an answer to another, both included, in their order and apart from each other.
#[derive(Clone, Debug, PartialEq)]
struct Spans<T>(Vec<(T, T)>);

/// Answers that come one after the other with none in between: whole numbers, days, minutes.
/// Above one of them is from the next one on, which is why a stretch always ends on an answer.
trait Stepped: Copy + Ord {
    const FIRST: Self;
    const LAST: Self;

    fn next(self) -> Option<Self>;
    fn previous(self) -> Option<Self>;
}

impl Possible {
    /// What a field of the kind can be answered at the moment `now`, which is what a date that
    /// has to be in the past goes up to. None for what is not a field. The past only grows, so
    /// rules that can hold together now always will.
    pub fn of(kind: &NodeKind, now: civil::DateTime) -> Option<Self> {
        let unlimited = Self::unlimited(kind)?;
        let answers = unlimited.answers.map(|answers| answers.limited(kind, now));

        Some(Possible {
            answers: answers.filter(|answers| !answers.is_empty()),
            ..unlimited
        })
    }

    /// What a field of the kind could be answered were it not for its limits: its bounds, and
    /// having to be positive or in the past. Rules that only this lets hold together are at
    /// odds with the limits rather than with each other.
    pub fn unlimited(kind: &NodeKind) -> Option<Self> {
        let answers = match kind {
            NodeKind::Page
            | NodeKind::Section
            | NodeKind::Repetition
            | NodeKind::FieldSet
            | NodeKind::Notice { .. } => return None,
            NodeKind::Text { .. } | NodeKind::TextLong { .. } => Answers::Text,
            NodeKind::Integer { .. } => Answers::numbers(0),
            NodeKind::Float { .. } => Answers::numbers(Schema::MAX_DECIMALS),
            NodeKind::Date { .. } => Answers::Dates(Spans::all()),
            NodeKind::DateTime { .. } => Answers::Moments(Spans::all()),
            NodeKind::Boolean { .. } => Answers::Boolean { yes: true, no: true },
            NodeKind::Choice { options, .. } => Answers::Choice(Options::of(options)),
            NodeKind::ChoiceList { options, .. } => Answers::Choices {
                left: Options::of(options),
                picked: HashSet::new(),
            },
        };

        Some(Possible {
            blank: true,
            answers: Some(answers),
        })
    }

    /// What is left of it once the field is what the predicate has it be. Only `Blank` holds of
    /// a field without an answer, and holds of no other.
    pub fn narrow(self, predicate: &Predicate) -> Self {
        match predicate {
            Predicate::Blank => Possible {
                blank: self.blank,
                answers: None,
            },
            Predicate::Present => Possible { blank: false, ..self },
            _ => Possible {
                blank: false,
                answers: self.answers.and_then(|answers| answers.narrow(predicate)),
            },
        }
    }

    /// Whether the field can be nothing any longer: neither answered nor left without an answer.
    pub fn is_empty(&self) -> bool {
        !self.blank && self.answers.is_none()
    }
}

impl Answers {
    /// All the numbers of so many decimals that can be answered.
    fn numbers(decimals: usize) -> Self {
        let most = NodeKind::MAX_SAFE_INTEGER as i64 * 10_i64.pow(decimals as u32);

        Answers::Numbers {
            decimals,
            spans: Spans(vec![(-most, most)]),
        }
    }

    /// Those of them that the limits of the field leave.
    fn limited(self, kind: &NodeKind, now: civil::DateTime) -> Self {
        match (self, kind) {
            (Answers::Numbers { decimals, spans }, NodeKind::Integer { positive, min, max, .. }) => {
                let spans = spans.between(positive.then_some(0), None).between(*min, *max);

                Answers::Numbers { decimals, spans }
            }
            (Answers::Numbers { decimals, spans }, NodeKind::Float { positive, min, max, .. }) => {
                let min = min.map(|min| counted(min, decimals).1);
                let max = max.map(|max| counted(max, decimals).0);
                let spans = spans.between(positive.then_some(0), None).between(min, max);

                Answers::Numbers { decimals, spans }
            }
            (Answers::Dates(spans), NodeKind::Date { past, min, max, .. }) => {
                let today = past.then_some(now.date());

                Answers::Dates(spans.between(*min, *max).between(None, today))
            }
            (Answers::Moments(spans), NodeKind::DateTime { past, min, max, .. }) => {
                let this_minute = past.then(|| now.date().at(now.hour(), now.minute(), 0, 0));

                Answers::Moments(spans.between(*min, *max).between(None, this_minute))
            }
            (answers, _) => answers,
        }
    }

    /// Those of them the predicate holds of, when it holds of any.
    fn narrow(self, predicate: &Predicate) -> Option<Self> {
        let left = match (self, predicate) {
            (Answers::Numbers { decimals, spans }, Predicate::Number(comparison, to)) => {
                let (below, above) = counted(*to, decimals);
                let spans = spans.compared(*comparison, below, above);

                Answers::Numbers { decimals, spans }
            }
            (Answers::Boolean { yes, no }, Predicate::Boolean(expected)) => Answers::Boolean {
                yes: yes && *expected,
                no: no && !*expected,
            },
            (Answers::Choice(options), Predicate::OneOf(named)) => Answers::Choice(options.among(named)),
            (Answers::Choice(options), Predicate::NoneOf(named)) => Answers::Choice(options.without(named)),
            (Answers::Choices { left, mut picked }, Predicate::Includes(option)) => {
                picked.insert(option.clone());

                Answers::Choices { left, picked }
            }
            (Answers::Choices { left, picked }, Predicate::Excludes(option)) => Answers::Choices {
                left: left.without(slice::from_ref(option)),
                picked,
            },
            (Answers::Dates(spans), Predicate::Date(comparison, to)) => {
                Answers::Dates(spans.compared(*comparison, *to, *to))
            }
            (Answers::Moments(spans), Predicate::DateTime(comparison, to)) => {
                Answers::Moments(spans.compared(*comparison, *to, *to))
            }
            // Nothing holds of an answer of another type than it was resolved for.
            _ => return None,
        };

        (!left.is_empty()).then_some(left)
    }

    fn is_empty(&self) -> bool {
        match self {
            Answers::Text => false,
            Answers::Numbers { spans, .. } => spans.is_empty(),
            Answers::Dates(spans) => spans.is_empty(),
            Answers::Moments(spans) => spans.is_empty(),
            Answers::Boolean { yes, no } => !yes && !no,
            Answers::Choice(options) => options.is_empty(),
            Answers::Choices { left, picked } => left.is_empty() || !picked.iter().all(|option| left.has(option)),
        }
    }
}

impl Options {
    fn of(options: &ChoiceOptions) -> Self {
        match options {
            ChoiceOptions::Inline { items, .. } => {
                Options::Only(items.iter().map(|item| item.option.id.clone()).collect())
            }
            ChoiceOptions::OptionSet { .. } => Options::AllBut(HashSet::new()),
        }
    }

    /// Those of them that are among the named ones.
    fn among(self, named: &[OptionId]) -> Self {
        let named = named.iter();

        Options::Only(match self {
            Options::Only(left) => named.filter(|option| left.contains(option)).cloned().collect(),
            Options::AllBut(gone) => named.filter(|option| !gone.contains(option)).cloned().collect(),
        })
    }

    fn without(self, named: &[OptionId]) -> Self {
        match self {
            Options::Only(mut left) => {
                for option in named {
                    left.remove(option);
                }

                Options::Only(left)
            }
            Options::AllBut(mut gone) => {
                gone.extend(named.iter().cloned());

                Options::AllBut(gone)
            }
        }
    }

    fn has(&self, option: &OptionId) -> bool {
        match self {
            Options::Only(left) => left.contains(option),
            Options::AllBut(gone) => !gone.contains(option),
        }
    }

    fn is_empty(&self) -> bool {
        matches!(self, Options::Only(left) if left.is_empty())
    }
}

impl<T: Stepped> Spans<T> {
    fn all() -> Self {
        Spans(vec![(T::FIRST, T::LAST)])
    }

    fn none() -> Self {
        Spans(Vec::new())
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Those of them from an answer to another, both included.
    fn within(self, from: T, to: T) -> Self {
        let clipped = self.0.into_iter().map(|(start, end)| (start.max(from), end.min(to)));

        Spans(clipped.filter(|(start, end)| start <= end).collect())
    }

    /// Those of them within the bounds, for the bounds there are.
    fn between(self, min: Option<T>, max: Option<T>) -> Self {
        self.within(min.unwrap_or(T::FIRST), max.unwrap_or(T::LAST))
    }

    fn from(self, from: Option<T>) -> Self {
        from.map_or_else(Self::none, |from| self.within(from, T::LAST))
    }

    fn up_to(self, to: Option<T>) -> Self {
        to.map_or_else(Self::none, |to| self.within(T::FIRST, to))
    }

    fn without(self, answer: T) -> Self {
        let before = self.clone().up_to(answer.previous());
        let after = self.from(answer.next());

        Spans(before.0.into_iter().chain(after.0).collect())
    }

    /// Those of them that compare this way to a value, given the answers right `below` and
    /// `above` it: both the value itself when it is one an answer can be, as a date always is.
    /// A number with decimals falls between two integers, none of which is equal to it.
    fn compared(self, comparison: Comparison, below: T, above: T) -> Self {
        let is_an_answer = below == above;

        match comparison {
            Comparison::Eq if is_an_answer => self.within(below, below),
            Comparison::Eq => Self::none(),
            Comparison::NotEq if is_an_answer => self.without(below),
            Comparison::NotEq => self,
            Comparison::Lt => self.up_to(above.previous()),
            Comparison::LtEq => self.within(T::FIRST, below),
            Comparison::Gt => self.from(below.next()),
            Comparison::GtEq => self.within(above, T::LAST),
        }
    }
}

impl Stepped for i64 {
    const FIRST: Self = i64::MIN;
    const LAST: Self = i64::MAX;

    fn next(self) -> Option<Self> {
        self.checked_add(1)
    }

    fn previous(self) -> Option<Self> {
        self.checked_sub(1)
    }
}

impl Stepped for civil::Date {
    /// The first year of an answer is written with four digits, as is the last.
    const FIRST: Self = civil::date(1, 1, 1);
    const LAST: Self = civil::Date::MAX;

    fn next(self) -> Option<Self> {
        self.tomorrow().ok()
    }

    fn previous(self) -> Option<Self> {
        self.yesterday().ok()
    }
}

impl Stepped for civil::DateTime {
    const FIRST: Self = civil::date(1, 1, 1).at(0, 0, 0, 0);
    const LAST: Self = civil::DateTime::MAX;

    fn next(self) -> Option<Self> {
        self.checked_add(1.minute()).ok()
    }

    fn previous(self) -> Option<Self> {
        self.checked_sub(1.minute()).ok()
    }
}

/// The numbers of so many decimals right below and above the number, counted in the smallest of
/// them: both the number itself when it has no more decimals. A number a rule compares answers
/// to is counted in thousandths exactly: see `is_countable`.
fn counted(number: f64, decimals: usize) -> (i64, i64) {
    let power = |decimals: usize| 10_i64.pow(decimals as u32);
    // The whole part is exact as it is: only the decimals have to be rounded.
    let decimal = (number.fract() * power(Schema::MAX_DECIMALS) as f64).round() as i64;
    let thousandths = number.trunc() as i64 * power(Schema::MAX_DECIMALS) + decimal;
    let step = power(Schema::MAX_DECIMALS - decimals);
    let below = thousandths.div_euclid(step);

    (below, below + i64::from(thousandths.rem_euclid(step) != 0))
}
