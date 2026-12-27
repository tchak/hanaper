//! What picking an option of a choice fills in other fields with: see "Fills" in design/atoms.md.

use std::collections::{BTreeMap, VecDeque};

use serde::Serialize;

use super::changeset::{at, is_live, said, says_what_main_says};
use super::{Answer, ApplicationAtom, ApplicationChangeset, AtomData, FilledFrom, Filling, Form, Overlay, Shown};
use crate::models::schema::condition::Value;
use crate::models::schema::{Audience, Cells, Node, NodeId, NodeKind, OptionId};
use crate::models::{Application, OptionSet, RowId, Schema, User};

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
        if !picks_an_option_that_fills(choice, answer) {
            return Ok(None);
        }

        let shown = self.shown_at(&choice.id, row, sequence).await?;

        Ok(picked_over(shown.as_ref(), choice, answer))
    }

    /// Fills in the fields the choice does with what its option has for them, over whatever they
    /// were answered. What was customised of a field since the same option filled it in is kept. An
    /// option that has nothing for a field only clears what another of the choice filled it in with.
    ///
    /// A choice that is given another option this way fills in its own fields in turn, which all
    /// come after it.
    pub(super) async fn fill_in(
        &self,
        writer: &User,
        schema: &Schema,
        choice: &Node,
        option: &OptionId,
        row: Option<&RowId>,
        sequence: i32,
    ) -> laravel::Result<()> {
        let mut picked = VecDeque::from([(choice, option.clone())]);

        while let Some((choice, option)) = picked.pop_front() {
            let Some(options) = choice.attributes.kind.options() else {
                continue;
            };
            let cells = OptionSet::cells_of(options, &option).await?;

            for field in self.fields_filled_by(schema, choice) {
                let shown = self.shown_at(&field.id, row, sequence).await?;
                let filled = filled_over(shown.as_ref(), field, choice, &option, &cells, false).await?;
                let Some((data, filling)) = filled else {
                    continue;
                };
                let next = match &data {
                    AtomData::Value(answer) => picked_over(shown.as_ref(), field, answer),
                    AtomData::Row(_) => None,
                };

                self.put(writer, field, row, data, Some(filling), sequence).await?;
                picked.extend(next.map(|option| (field, option)));
            }
        }

        Ok(())
    }

    /// Takes back what the buffer filled in from the choice, but for what its editor customised. A
    /// choice that is taken back takes what it filled in with it.
    pub(super) async fn revert_filled_by(
        &self,
        schema: &Schema,
        choice: &Node,
        row: Option<&RowId>,
    ) -> laravel::Result<()> {
        let mut reverted = VecDeque::from([choice]);

        while let Some(choice) = reverted.pop_front() {
            for field in self.fields_filled_by(schema, choice) {
                let Some(written) = self.atoms().filter(at(&field.id, row)).first().await? else {
                    continue;
                };
                let is_as_filled = written
                    .filling()
                    .is_some_and(|filling| filling.is_from(choice) && filling.is_answered(&written.data, field));

                if is_as_filled {
                    written.delete().await?;
                    reverted.push_back(field);
                }
            }
        }

        Ok(())
    }

    /// The fields the choice fills in, as the buffer has them, with those of the choices it fills
    /// in: what a write changes of them all is told at once.
    pub(super) async fn filled_by(
        &self,
        application: &Application,
        schema: &Schema,
        choice: &Node,
        row: Option<&RowId>,
    ) -> laravel::Result<FilledFields> {
        let choices = filled_through(schema, choice);
        let mut filled = self.read_only_filled_by(application, schema, &choices, row).await?;
        let fields: Vec<&Node> = choices
            .iter()
            .flat_map(|choice| self.fields_filled_by(schema, choice))
            .collect();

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

    /// The read-only fields the choices fill in, which the buffer has nothing of: they are worked out.
    async fn read_only_filled_by(
        &self,
        application: &Application,
        schema: &Schema,
        choices: &[&Node],
        row: Option<&RowId>,
    ) -> laravel::Result<FilledFields> {
        let fields: Vec<&Node> = choices.iter().flat_map(|choice| read_only_of(schema, choice)).collect();

        if fields.is_empty() {
            return Ok(FilledFields::new());
        }

        let overlay = Overlay::of(application, self, schema).await?;

        Ok(fields
            .into_iter()
            .map(|field| {
                let atom = overlay
                    .read_only
                    .iter()
                    .find(|atom| atom.node_id == field.id && atom.row_id.as_ref() == row);
                let state = atom.map(|atom| FilledIn {
                    value: match &atom.data {
                        AtomData::Value(answer) => answer.shown_as(field),
                        AtomData::Row(_) => None,
                    },
                    filled: atom.filled.as_ref().and_then(|filled| filled.shown_as(field)),
                    in_conflict: false,
                });

                (field.id.clone(), state)
            })
            .collect())
    }

    /// The fields the choice fills in that the changeset is written to. Those for the reviewers only
    /// that a choice for everyone fills in are left to its merge: see `Overlay::fills`. So are the
    /// read-only ones: see `Overlay::fill_in_read_only`.
    fn fields_filled_by<'a>(&self, schema: &'a Schema, choice: &Node) -> Vec<&'a Node> {
        choice
            .fills()
            .iter()
            .filter_map(|fill| schema.node(&fill.node))
            .filter(|field| field.attributes.audience == self.kind.audience() && !field.attributes.read_only)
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
        match self.written_at(node, row).await? {
            Some(atom) => Ok(Some(atom)),
            None => self.on_main_at(node, row, sequence).await,
        }
    }
}

impl Overlay<'_> {
    /// Works out what the read-only fields are answered: what the option picked of their choice has
    /// for them, and nothing once none is, or once the choice is hidden. What main has from the
    /// same option is left as it is, whatever the option has by now. Nobody could correct an answer
    /// that was left behind, or settle a conflict over it, so none is ever written to a buffer.
    ///
    /// The choices are taken in the order of the schema, as what one fills in can hide or show the
    /// next.
    pub(super) async fn fill_in_read_only(&mut self) -> laravel::Result<()> {
        let schema = self.schema;
        let mut form = self.form();
        let mut answered = self.read_only.len();

        for place in schema.placed() {
            let choice = place.node;
            let fields: Vec<&Node> = read_only_of(schema, choice).collect();
            let Some(options) = choice.attributes.kind.options().filter(|_| !fields.is_empty()) else {
                continue;
            };

            if self.read_only.len() > answered {
                form = self.form();
                answered = self.read_only.len();
            }

            let rows: Vec<Option<&RowId>> = match place.repetition {
                Some(repetition) => form.rows(repetition).iter().map(Some).collect(),
                None => vec![None],
            };
            let picked: Vec<(Option<&RowId>, Option<&OptionId>)> = rows
                .into_iter()
                .map(|row| (row, picked_of(&form, choice, row)))
                .collect();
            let named: Vec<&OptionId> = picked.iter().filter_map(|(_, option)| *option).collect();
            let cells = OptionSet::cells_of_each(options, &named).await?;

            for (row, option) in picked {
                let filling = option.map(|option| (option, cells.get(option)));
                let is_shown = form.is_shown(&choice.id, row);

                for &field in &fields {
                    let filled = self
                        .read_only_over_main(field, choice, row, filling.filter(|_| is_shown))
                        .await?;
                    self.read_only.extend(filled);

                    if !is_shown {
                        // Main may have what the option fills in already, which is blank meanwhile.
                        let withheld = self.read_only_over_main(field, choice, row, filling).await?;
                        let on_main = self.main.atoms.get(&(field.id.clone(), row.cloned(), None));
                        self.withheld.extend(withheld.or_else(|| on_main.cloned()));
                    }
                }
            }
        }

        Ok(())
    }

    /// What the read-only field is answered in the row, when it isn't what main has.
    async fn read_only_over_main(
        &self,
        field: &Node,
        choice: &Node,
        row: Option<&RowId>,
        picked: Option<(&OptionId, Option<&Cells>)>,
    ) -> laravel::Result<Option<ApplicationAtom>> {
        let atom_of = |node: &NodeId| (node.clone(), row.cloned(), None);
        let on_main = self.main.atoms.get(&atom_of(&field.id));
        let filling = picked.and_then(|(option, cells)| {
            Some(Filling {
                with: Answer::of_cell(field, cells?.get(&field.id)?)?,
                from: FilledFrom::Option {
                    node: choice.id.clone(),
                    option: option.clone(),
                },
            })
        });
        let is_from_picked = on_main.is_some_and(|on_main| {
            on_main.filling().is_some_and(|filling| {
                filling.is_from_option(choice, picked.map(|(option, _)| option))
                    && filling.is_answered(&on_main.data, field)
            })
        });

        if is_from_picked {
            return Ok(None);
        }

        let data = AtomData::Value(match &filling {
            Some(filling) => filling.with.clone(),
            None => Answer::sent(field, None).await?,
        });

        if filling.is_none() && says_what_main_says(&data, on_main.map(|on_main| &on_main.data), field) {
            return Ok(None);
        }

        // It is written along with the choice or, once the choice has no answer, over what main has.
        let key = atom_of(&choice.id);
        let Some(written) = self.buffer.get(&key).or(self.main.atoms.get(&key)).or(on_main) else {
            return Ok(None);
        };
        let (filled, filled_from) = filling.map(|filling| (filling.with, filling.from)).unzip();

        Ok(Some(ApplicationAtom {
            node_id: field.id.clone(),
            data,
            filled,
            filled_from,
            replaces_id: on_main.map(|on_main| on_main.id),
            base: self.main.sequence,
            since: None,
            until: None,
            ..written.clone()
        }))
    }

    /// What a merge writes of the read-only fields: those that the result hides aren't answered.
    pub(super) fn shown_read_only(&self, form: &Form) -> Vec<&ApplicationAtom> {
        self.read_only
            .iter()
            .filter(|atom| form.is_shown(&atom.node_id, atom.row_id.as_ref()))
            .collect()
    }

    /// What the merge fills in of the fields for the reviewers only: those of the choices for
    /// everyone that the buffer picks an option of, over main as it is. The atoms of the buffer
    /// that are merged are `kept`. The fields are taken in the order of the schema, as what fills
    /// one in can hide or show those after it, and one that is hidden isn't filled in. A choice
    /// among them that is given another option fills in its own fields in turn: nobody wrote to it
    /// for them to be filled in sooner.
    pub(super) async fn fills(&self, kept: &[&ApplicationAtom]) -> laravel::Result<Vec<ApplicationAtom>> {
        let mut picks = Vec::new();

        for place in self.schema.placed() {
            let choice = place.node;

            if self.fills_for_reviewers(choice) {
                let picking = kept.iter().copied().filter(|atom| atom.node_id == choice.id);

                picks.extend(self.picks_of(choice, picking).await?);
            }
        }

        let mut fills: Vec<ApplicationAtom> = Vec::new();

        if picks.is_empty() {
            return Ok(fills);
        }

        let mut form = self.form();
        let mut shown = 0;

        for place in self.schema.placed() {
            let field = place.node;
            // Those for everyone were filled in when their choice was written to.
            let filling: Vec<&Pick> = picks
                .iter()
                .filter(|_| field.attributes.audience == Audience::Reviewers)
                .filter(|pick| pick.choice.fills().iter().any(|fill| fill.node == field.id))
                .collect();

            if filling.is_empty() {
                continue;
            }

            // What was filled in since may hide the field, or show it.
            if fills.len() > shown {
                form = self.with(fills.iter().cloned()).on(self.schema);
                shown = fills.len();
            }

            let mut filled_in_turn = Vec::new();

            for Pick {
                atom: picked,
                choice,
                cells,
                option,
            } in filling
            {
                let row = picked.row_id.as_ref();

                if !form.is_shown(&field.id, row) {
                    continue;
                }

                let on_main = self.main.atoms.get(&(field.id.clone(), row.cloned(), None));
                let Some((data, filling)) = filled_over(on_main, field, choice, option, cells, true).await? else {
                    continue;
                };
                // It is written along with the choice: in its changeset, and in its row.
                let fill = ApplicationAtom {
                    node_id: field.id.clone(),
                    data,
                    filled: Some(filling.with),
                    filled_from: Some(filling.from),
                    replaces_id: on_main.map(|on_main| on_main.id),
                    base: self.main.sequence,
                    ..picked.clone()
                };

                if !self.is_as_on_main(&fill, &place) {
                    filled_in_turn.push(fill);
                }
            }

            let picked_in_turn = self.picks_of(field, &filled_in_turn).await?;

            picks.extend(picked_in_turn);
            fills.extend(filled_in_turn);
        }

        Ok(fills)
    }

    /// The atoms that pick another option of the choice than main has, each with what its option
    /// has for the fields the choice fills in: the options are looked up together, whatever their
    /// rows.
    async fn picks_of<'a>(
        &self,
        choice: &'a Node,
        atoms: impl IntoIterator<Item = &ApplicationAtom>,
    ) -> laravel::Result<Vec<Pick<'a>>> {
        let Some(options) = choice.attributes.kind.options().filter(|_| !choice.fills().is_empty()) else {
            return Ok(Vec::new());
        };
        let picked: Vec<(&ApplicationAtom, OptionId)> = atoms
            .into_iter()
            .filter_map(|atom| Some((atom, self.newly_picked(choice, atom)?)))
            .collect();
        let named: Vec<&OptionId> = picked.iter().map(|(_, option)| option).collect();
        let cells = OptionSet::cells_of_each(options, &named).await?;

        Ok(picked
            .into_iter()
            .map(|(atom, option)| Pick {
                atom: atom.clone(),
                choice,
                cells: cells.get(&option).cloned().unwrap_or_default(),
                option,
            })
            .collect())
    }

    /// The option the atom picks of the choice, when it isn't the one main has.
    fn newly_picked(&self, choice: &Node, atom: &ApplicationAtom) -> Option<OptionId> {
        let AtomData::Value(answer) = &atom.data else {
            return None;
        };
        let Some(Shown::Choice(option)) = answer.shown_as(choice) else {
            return None;
        };
        let on_main = match self.main.atoms.get(&super::key(atom)).map(|on_main| &on_main.data) {
            Some(AtomData::Value(on_main)) => said(Some(on_main), choice),
            _ => None,
        };

        (said(Some(answer), choice) != on_main).then_some(option.id)
    }

    fn fills_for_reviewers(&self, choice: &Node) -> bool {
        choice
            .fills()
            .iter()
            .filter_map(|fill| self.schema.node(&fill.node))
            .any(|field| crosses_audiences(choice, field))
    }
}

/// An option that a merge picks of a choice: the atom that picks it, and what it has for the fields
/// the choice fills in.
struct Pick<'a> {
    atom: ApplicationAtom,
    choice: &'a Node,
    cells: Cells,
    option: OptionId,
}

/// Whether the answer is an option of a choice that fills in fields.
fn picks_an_option_that_fills(choice: &Node, answer: &Answer) -> bool {
    matches!(answer, Answer::Choice { value: Some(_) }) && !choice.fills().is_empty()
}

/// The option the answer picks of the choice, when the choice fills in fields and its editor isn't
/// `shown` to have picked that one already.
fn picked_over(shown: Option<&ApplicationAtom>, choice: &Node, answer: &Answer) -> Option<OptionId> {
    let Answer::Choice { value: Some(option) } = answer else {
        return None;
    };
    let is_picked = shown.is_some_and(|shown| match &shown.data {
        AtomData::Value(shown) => said(Some(shown), choice) == said(Some(answer), choice),
        AtomData::Row(_) => false,
    });

    (!is_picked && !choice.fills().is_empty()).then(|| option.id.clone())
}

/// The choice, then the choices it fills in, and those they do in turn. A choice only fills in
/// fields that come after it, and each of them is filled in by one choice at most.
fn filled_through<'a>(schema: &'a Schema, choice: &'a Node) -> Vec<&'a Node> {
    let mut choices = vec![choice];
    let mut next = 0;

    while let Some(choice) = choices.get(next).copied() {
        let filled = choice.fills().iter().filter_map(|fill| schema.node(&fill.node));

        choices.extend(filled.filter(|field| !field.fills().is_empty()));
        next += 1;
    }

    choices
}

/// What a field is answered once the option of the choice is picked, and what fills it in, over what
/// it is answered until then. None when the option leaves it alone: it has nothing for the field,
/// and no other of the choice filled it in.
///
/// What was customised is kept when the same option filled the field in last, and whichever did when
/// the field is `unseen` by whoever picks the option, as a merge fills it in: they can't tell what
/// they would overwrite.
async fn filled_over(
    shown: Option<&ApplicationAtom>,
    field: &Node,
    choice: &Node,
    option: &OptionId,
    cells: &Cells,
    unseen: bool,
) -> laravel::Result<Option<(AtomData, Filling)>> {
    let from = FilledFrom::Option {
        node: choice.id.clone(),
        option: option.clone(),
    };
    let last = shown.and_then(ApplicationAtom::filling);
    let with = match cells.get(&field.id) {
        Some(cell) => Answer::of_option_cell(field, cell).await?,
        None => None,
    };
    let with = match with {
        Some(answer) => answer,
        None if last.as_ref().is_some_and(|last| last.is_from(choice)) => Answer::sent(field, None).await?,
        None => return Ok(None),
    };
    let is_same_source = last.as_ref().is_some_and(|last| last.from == from);
    let kept = shown
        .filter(|_| is_same_source || unseen)
        .filter(|shown| match &last {
            Some(last) => !last.is_answered(&shown.data, field),
            None => !says_what_main_says(&shown.data, None, field),
        })
        .map(|shown| shown.data.clone());

    Ok(Some((
        kept.unwrap_or_else(|| AtomData::Value(with.clone())),
        Filling { with, from },
    )))
}

/// The read-only fields that the choice fills in.
fn read_only_of<'a>(schema: &'a Schema, choice: &'a Node) -> impl Iterator<Item = &'a Node> {
    choice
        .fills()
        .iter()
        .filter_map(|fill| schema.node(&fill.node))
        .filter(|field| field.attributes.read_only)
}

/// The option that is picked of the choice in the row, whether the choice is shown or not.
fn picked_of<'a>(form: &'a Form, choice: &Node, row: Option<&RowId>) -> Option<&'a OptionId> {
    match form.value(&choice.id, row) {
        Some(Shown::Choice(option)) => Some(&option.id),
        _ => None,
    }
}

/// Whether the field is for the reviewers only, and the choice that fills it in for everyone.
fn crosses_audiences(choice: &Node, field: &Node) -> bool {
    choice.attributes.audience != field.attributes.audience
}

impl Filling {
    /// Whether an option of the choice filled the field in, whichever it was.
    fn is_from(&self, choice: &Node) -> bool {
        match &self.from {
            FilledFrom::Option { node, .. } => *node == choice.id,
            FilledFrom::Query => false,
        }
    }

    /// Whether it was that option of the choice which filled the field in.
    fn is_from_option(&self, choice: &Node, picked: Option<&OptionId>) -> bool {
        match &self.from {
            FilledFrom::Option { node, option } => *node == choice.id && Some(option) == picked,
            FilledFrom::Query => false,
        }
    }

    /// Whether the field is answered what it was filled in with, rather than customised.
    pub(crate) fn is_answered(&self, data: &AtomData, field: &Node) -> bool {
        match data {
            AtomData::Value(answer) => said(Some(answer), field) == said(Some(&self.with), field),
            AtomData::Row(_) => false,
        }
    }
}

impl Answer {
    /// The answer an option gives to the field with the cell it has for it: the option of a choice
    /// that the cell names, and what any other field reads of it.
    async fn of_option_cell(field: &Node, cell: &str) -> laravel::Result<Option<Answer>> {
        match &field.attributes.kind {
            NodeKind::Choice { options, .. } => {
                let named = OptionSet::named_by(options, cell).await?;

                Ok(named.map(|option| Answer::Choice { value: Some(option) }))
            }
            _ => Ok(Answer::of_cell(field, cell)),
        }
    }

    /// The answer the cell of a spreadsheet gives to the field, counted in its unit: see
    /// `NodeKind::read`. None for a cell that has nothing for it, or a text longer than it takes.
    pub(super) fn of_cell(field: &Node, cell: &str) -> Option<Answer> {
        let kind = &field.attributes.kind;

        Some(match (kind, kind.read(cell).ok()?) {
            (NodeKind::Text { .. }, Value::Text(text)) => Answer::Text { value: Some(text) },
            (NodeKind::TextLong { .. }, Value::Text(text)) => Answer::TextLong { value: Some(text) },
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
