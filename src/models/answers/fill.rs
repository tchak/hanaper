//! What picking an option of a choice fills in other fields with: see "Fills" in design/atoms.md.

use std::collections::BTreeMap;

use serde::Serialize;

use super::changeset::{at, is_live, said};
use super::{Answer, ApplicationAtom, ApplicationChangeset, AtomData, FilledFrom, Filling, Shown};
use crate::models::schema::condition::Value;
use crate::models::schema::{Node, NodeId, NodeKind, OptionId};
use crate::models::{OptionSet, RowId, Schema, User};

/// The fields a choice fills in, in the row it is in, as a buffer has them. None for one that the
/// buffer changes nothing of, which is as main has it.
pub type FilledFields = BTreeMap<NodeId, Option<FilledIn>>;

/// A field that a choice fills in, as its editor is shown it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FilledIn {
    pub value: Option<Shown>,
    /// What it was last filled in with, which its editor may have changed since: see `Form::filled`.
    pub filled: Option<Shown>,
    /// Whether main has something else by now than what it was written over.
    pub in_conflict: bool,
}

impl ApplicationChangeset {
    /// The option the answer picks that its editor isn't shown to have picked already. Picking the
    /// same again, as to keep it over what main has by now, fills in nothing: each of the fields has
    /// a conflict of its own to settle.
    pub(super) async fn newly_picked(
        &self,
        choice: &Node,
        answer: &Answer,
        row: Option<&RowId>,
        sequence: i32,
    ) -> laravel::Result<Option<OptionId>> {
        let Answer::Choice { value: Some(option) } = answer else {
            return Ok(None);
        };
        if choice.fills().is_empty() {
            return Ok(None);
        }

        let shown = self.shown_at(&choice.id, row, sequence).await?;
        let is_picked = shown.is_some_and(|shown| match &shown.data {
            AtomData::Value(shown) => said(Some(shown), choice) == said(Some(answer), choice),
            AtomData::Row(_) => false,
        });

        Ok((!is_picked).then(|| option.id.clone()))
    }

    /// Fills in the fields the choice does with what its option has for them, over whatever they
    /// were answered. What was customised of a field since the same option filled it in is kept. An
    /// option that has nothing for a field only clears what another of the choice filled it in with.
    pub(super) async fn fill_in(
        &self,
        writer: &User,
        schema: &Schema,
        choice: &Node,
        option: &OptionId,
        row: Option<&RowId>,
        sequence: i32,
    ) -> laravel::Result<()> {
        let Some(options) = choice.attributes.kind.options() else {
            return Ok(());
        };
        let cells = OptionSet::cells_of(options, option).await?;
        let from = FilledFrom::Option {
            node: choice.id.clone(),
            option: option.clone(),
        };

        for field in self.fields_filled_by(schema, choice) {
            let shown = self.shown_at(&field.id, row, sequence).await?;
            let last = shown.as_ref().and_then(ApplicationAtom::filling);
            let is_filled_by_choice = last.as_ref().is_some_and(|last| last.is_from(choice));

            let with = match cells.get(&field.id).and_then(|cell| Answer::of_cell(field, cell)) {
                Some(answer) => answer,
                None if is_filled_by_choice => Answer::sent(field, None).await?,
                None => continue,
            };
            let kept = shown
                .zip(last)
                .filter(|(shown, last)| last.from == from && !last.is_answered(&shown.data, field))
                .map(|(shown, _)| shown.data);
            let data = kept.unwrap_or_else(|| AtomData::Value(with.clone()));
            let filling = Filling {
                with,
                from: from.clone(),
            };

            self.put(writer, field, row, data, Some(filling), sequence).await?;
        }

        Ok(())
    }

    /// Takes back what the buffer filled in from the choice, but for what its editor customised.
    pub(super) async fn revert_filled_by(
        &self,
        schema: &Schema,
        choice: &Node,
        row: Option<&RowId>,
    ) -> laravel::Result<()> {
        for field in self.fields_filled_by(schema, choice) {
            let Some(written) = self.atoms().filter(at(&field.id, row)).first().await? else {
                continue;
            };
            let is_as_filled = written
                .filling()
                .is_some_and(|filling| filling.is_from(choice) && filling.is_answered(&written.data, field));

            if is_as_filled {
                written.delete().await?;
            }
        }

        Ok(())
    }

    /// The fields the choice fills in, as the buffer has them.
    pub(super) async fn filled_by(
        &self,
        schema: &Schema,
        choice: &Node,
        row: Option<&RowId>,
    ) -> laravel::Result<FilledFields> {
        let mut filled = FilledFields::new();
        let fields = self.fields_filled_by(schema, choice);

        if fields.is_empty() {
            return Ok(filled);
        }

        let written = self.written().await?;

        for field in fields {
            let atom = written
                .iter()
                .find(|atom| atom.node_id == field.id && atom.row_id.as_ref() == row);
            let state = match atom {
                Some(atom) => {
                    let on_main = self.on_main(&field.id, row).filter(is_live()).first().await?;

                    Some(FilledIn {
                        value: match &atom.data {
                            AtomData::Value(answer) => answer.shown_as(field),
                            AtomData::Row(_) => None,
                        },
                        filled: atom.filled.as_ref().and_then(|filled| filled.shown_as(field)),
                        in_conflict: atom.replaces_id != on_main.map(|on_main| on_main.id),
                    })
                }
                None => None,
            };

            filled.insert(field.id.clone(), state);
        }

        Ok(filled)
    }

    /// The fields the choice fills in that the changeset is written to. Those for the reviewers only
    /// that a choice for everyone fills in are left to its merge.
    fn fields_filled_by<'a>(&self, schema: &'a Schema, choice: &Node) -> Vec<&'a Node> {
        choice
            .fills()
            .iter()
            .filter_map(|fill| schema.node(&fill.node))
            .filter(|field| field.attributes.audience == self.kind.audience())
            .collect()
    }

    /// The atom of the key as an editor who was shown main at the sequence sees it: that of the
    /// buffer, with what it stands for, or that of main.
    async fn shown_at(
        &self,
        node: &NodeId,
        row: Option<&RowId>,
        sequence: i32,
    ) -> laravel::Result<Option<ApplicationAtom>> {
        let written = self.written().await?;

        match written
            .into_iter()
            .find(|atom| atom.node_id == *node && atom.row_id.as_ref() == row)
        {
            Some(atom) => Ok(Some(atom)),
            None => self.on_main_at(node, row, sequence).await,
        }
    }
}

impl Filling {
    /// Whether an option of the choice filled the field in, whichever it was.
    fn is_from(&self, choice: &Node) -> bool {
        match &self.from {
            FilledFrom::Option { node, .. } => *node == choice.id,
        }
    }

    /// Whether the field is answered what it was filled in with, rather than customised.
    fn is_answered(&self, data: &AtomData, field: &Node) -> bool {
        match data {
            AtomData::Value(answer) => said(Some(answer), field) == said(Some(&self.with), field),
            AtomData::Row(_) => false,
        }
    }
}

impl Answer {
    /// The answer the cell of a spreadsheet gives to the field, counted in its unit: see
    /// `NodeType::read`. None for a cell that has nothing for it, or a text longer than it takes.
    fn of_cell(field: &Node, cell: &str) -> Option<Answer> {
        let kind = &field.attributes.kind;
        let is_taken = |text: &str, max_length: &Option<u32>| {
            max_length.is_none_or(|max_length| text.chars().count() <= max_length as usize)
        };

        Some(match (kind, kind.node_type().read(cell)?) {
            (NodeKind::Text { max_length, .. }, Value::Text(text)) if is_taken(&text, max_length) => {
                Answer::Text { value: Some(text) }
            }
            (NodeKind::TextLong { max_length, .. }, Value::Text(text)) if is_taken(&text, max_length) => {
                Answer::TextLong { value: Some(text) }
            }
            (NodeKind::Integer { unit, .. }, Value::Number(number)) => Answer::Integer {
                unit: *unit,
                value: Some(number as i64),
            },
            (NodeKind::Float { unit, .. }, Value::Number(number)) => Answer::Float {
                unit: *unit,
                value: Some(number),
            },
            (NodeKind::Date { .. }, Value::Date(date)) => Answer::Date { value: Some(date) },
            (NodeKind::DateTime { .. }, Value::DateTime(moment)) => Answer::DateTime { value: Some(moment) },
            (NodeKind::Boolean { .. }, Value::Boolean(boolean)) => Answer::Boolean { value: Some(boolean) },
            _ => return None,
        })
    }
}
