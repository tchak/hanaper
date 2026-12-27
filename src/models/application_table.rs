use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::str::Uuid;
use serde::Serialize;

use crate::models::schema::{AggregateSchema, NodeId, NodeKind};
use crate::models::{Answers, Application, Form, RowId, Shown, ViewColumn};

/// The applications of a repository as its reviewers' table holds them, in the columns of a view:
/// a line for each application, and under it a line for each row of the repetitions that a column
/// is in. What the applications answer is shown as the aggregate of the repository's schemas has
/// it, which the columns come from: in its latest type and unit, by its latest conditions. A
/// spreadsheet of the table is these lines, flattened.
pub struct ApplicationTable<'a> {
    schema: &'a AggregateSchema,
    /// The nodes the columns show, in the order of the table.
    columns: Vec<TableNode<'a>>,
}

/// A line of the table: the application's own, or one for a row of its repetitions.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    /// The row the line is for, which it is named by. None for the application's own line.
    #[serde(flatten)]
    pub row: Option<LineRow>,
    /// What the line shows in the columns of the nodes, by their ids. A field shows its answer,
    /// and a repetition how many rows it has. A column that is hidden, or has nothing to show, is
    /// left out.
    pub values: BTreeMap<NodeId, Shown>,
}

/// A row of a repetition, which stays the same row when rows are moved or deleted, unlike its
/// place among them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LineRow {
    pub repetition: NodeId,
    pub id: RowId,
}

/// A node the table has a column for, and the repetition it is in.
struct TableNode<'a> {
    id: &'a NodeId,
    repetition: Option<&'a NodeId>,
    is_repetition: bool,
}

impl<'a> ApplicationTable<'a> {
    /// The table of the columns, the nodes of which are those of the aggregate.
    pub fn new(schema: &'a AggregateSchema, columns: &[&ViewColumn]) -> Self {
        let shown: HashSet<&NodeId> = columns
            .iter()
            .filter_map(|column| match column {
                ViewColumn::Node(id) => Some(id),
                _ => None,
            })
            .collect();
        let columns = schema
            .placed()
            .into_iter()
            .filter(|place| shown.contains(&place.node.id))
            .map(|place| TableNode {
                id: &place.node.id,
                repetition: place.repetition,
                is_repetition: place.node.attributes.kind == NodeKind::Repetition,
            })
            .collect();

        Self { schema, columns }
    }

    /// The lines of each of the applications, by their ids, the application's own first. What
    /// they answer is read in one query, for the nodes of the columns and what their conditions
    /// need only.
    pub async fn lines(&self, applications: &[Application]) -> laravel::Result<HashMap<Uuid, Vec<Line>>> {
        // Without a column to show an answer in, each has its own line and nothing is read.
        if self.columns.is_empty() {
            let own = Line {
                row: None,
                values: BTreeMap::new(),
            };

            return Ok(applications
                .iter()
                .map(|application| (application.id, vec![own.clone()]))
                .collect());
        }

        let needed = self.schema.needed_for(self.columns.iter().map(|column| column.id));
        let answers = Answers::main_of_each(applications, &needed).await?;

        Ok(answers
            .into_iter()
            .map(|(id, answers)| (id, self.lines_of(&answers.on(self.schema))))
            .collect())
    }

    /// The application's line, then those of the rows of each repetition a column is in, the
    /// repetitions in the order of the schema and their rows in their order. Joining them would
    /// give a line for each pair of rows. A hidden repetition has no lines.
    fn lines_of(&self, form: &Form) -> Vec<Line> {
        let mut lines = vec![Line {
            row: None,
            values: self.values(form, None),
        }];
        let mut repetitions: Vec<&NodeId> = Vec::new();

        for repetition in self.columns.iter().filter_map(|column| column.repetition) {
            if !repetitions.contains(&repetition) {
                repetitions.push(repetition);
            }
        }

        for repetition in repetitions {
            if !form.is_shown(repetition, None) {
                continue;
            }

            lines.extend(form.rows(repetition).iter().map(|row| Line {
                row: Some(LineRow {
                    repetition: repetition.clone(),
                    id: row.clone(),
                }),
                values: self.values(form, Some((repetition, row))),
            }));
        }

        lines
    }

    /// What the columns of the line show: those outside any repetition on the application's
    /// line, and those of the row's repetition on the row's.
    fn values(&self, form: &Form, row: Option<(&NodeId, &RowId)>) -> BTreeMap<NodeId, Shown> {
        let repetition = row.map(|(repetition, _)| repetition);
        let row = row.map(|(_, row)| row);

        self.columns
            .iter()
            .filter(|column| column.repetition == repetition)
            .filter(|column| form.is_shown(column.id, row))
            .filter_map(|column| {
                let shown = match column.is_repetition {
                    true => Some(Shown::Integer(form.rows(column.id).len() as i64)),
                    false => form.value(column.id, row).cloned(),
                };

                shown.map(|shown| (column.id.clone(), shown))
            })
            .collect()
    }
}
