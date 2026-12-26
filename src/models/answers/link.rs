//! The answers a start link comes with, which fill in the draft it starts: see "Fills" in
//! design/atoms.md.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{Answer, ApplicationChangeset, AtomData, FilledFrom, Filling};
use crate::models::schema::{Audience, Node, NodeKind};
use crate::models::{OptionSet, Schema, User};

/// What a link gives as answers, by the ids of their fields, before any form tells what it makes of
/// them: `?answers[r574]=Paris`, or `?answers[r574][]=Paris&answers[r574][]=Lyon` for a list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkAnswers(BTreeMap<String, Vec<String>>);

impl LinkAnswers {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The query parameters that give the same answers, for another link to come with them.
    pub fn to_query(&self) -> Vec<(String, &str)> {
        self.0
            .iter()
            .flat_map(|(field, given)| {
                let name = match given.len() {
                    1 => format!("answers[{field}]"),
                    _ => format!("answers[{field}][]"),
                };

                given.iter().map(move |given| (name.clone(), given.as_str()))
            })
            .collect()
    }

    /// What the form makes of them, in its order. Whoever made the link may have been wrong about the
    /// form, which may also have changed since: what it can't read is left for the applicant to
    /// answer. So is a field in a repetition, which has no row to go in, and one for the reviewers
    /// only or that is read-only, which isn't the applicant's to fill in.
    pub async fn on<'a>(&self, schema: &'a Schema) -> laravel::Result<Vec<(&'a Node, Answer)>> {
        let mut answers = Vec::new();

        for place in schema.placed() {
            let node = place.node;
            let Some(given) = self.0.get(node.id.as_str()) else {
                continue;
            };

            if place.repetition.is_none()
                && node.attributes.audience == Audience::Everyone
                && !node.attributes.read_only
                && let Some(answer) = Answer::given(node, given).await?
            {
                answers.push((node, answer));
            }
        }

        Ok(answers)
    }
}

impl From<BTreeMap<String, Value>> for LinkAnswers {
    fn from(parameters: BTreeMap<String, Value>) -> Self {
        let text = |given: Value| match given {
            Value::String(text) => Some(text),
            _ => None,
        };

        LinkAnswers(
            parameters
                .into_iter()
                .map(|(field, given)| match given {
                    Value::Array(given) => (field, given.into_iter().filter_map(text).collect()),
                    given => (field, Vec::from_iter(text(given))),
                })
                .filter(|(_, given): &(_, Vec<_>)| !given.is_empty())
                .collect(),
        )
    }
}

impl Answer {
    /// The answer a link gives to the field: an option by its id, its value or its label, and
    /// anything else as the cell of a spreadsheet does.
    async fn given(field: &Node, given: &[String]) -> laravel::Result<Option<Answer>> {
        Ok(match (&field.attributes.kind, given) {
            (NodeKind::Choice { options, .. }, [given]) => OptionSet::named_any(options, std::slice::from_ref(given))
                .await?
                .pop()
                .map(|option| Answer::Choice { value: Some(option) }),
            (NodeKind::ChoiceList { options, .. }, given) => Some(OptionSet::named_any(options, given).await?)
                .filter(|options| !options.is_empty())
                .map(|options| Answer::ChoiceList { value: Some(options) }),
            (_, [given]) => Answer::of_cell(field, given),
            _ => None,
        })
    }
}

impl ApplicationChangeset {
    /// Fills in a draft that was just opened with the answers of the link it was started from.
    /// A choice fills in the fields it does, as when its option is picked, but for those the link
    /// has an answer to: they come after it.
    pub(in crate::models) async fn fill_in_from(
        &self,
        link: &LinkAnswers,
        writer: &User,
        schema: &Schema,
    ) -> laravel::Result<()> {
        for (field, answer) in link.on(schema).await? {
            let picked = self.newly_picked(field, &answer, None, 0).await?;
            let filling = Filling {
                with: answer.clone(),
                from: FilledFrom::Query,
            };

            self.put(writer, field, None, AtomData::Value(answer), Some(filling), 0)
                .await?;
            if let Some(option) = picked {
                self.fill_in(writer, schema, field, &option, None, 0).await?;
            }
        }

        Ok(())
    }
}
