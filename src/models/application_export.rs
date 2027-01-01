use std::collections::HashMap;
use std::fs::File;

use laravel::lang;
use laravel::prelude::*;
use laravel::task;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

use super::schema::{AggregateFillable, AggregateSchema, NodeId, Unit};
use super::{
    Application, ApplicationTable, Line, Repository, RepositoryLabel, RepositoryView, Shown, User, ViewColumn,
};
use crate::config::documents::Documents;
use crate::spreadsheet::{Cell, Format, WriteError, Writer};
use crate::text::file_safe;

/// How many applications are read at a time.
const PER_PAGE: u64 = 200;

/// How many lines are held before they are written: an application has one for each row of its
/// repetitions, each with a cell for every column.
const LINES_PER_WRITE: usize = 2_000;

/// The table of a repository's applications as a spreadsheet, in the columns of a reviewer's view:
/// every application submitted to their teams, each on a line followed by those of its rows. The
/// line of a row only repeats the id of its application, so nothing is counted twice, and tells
/// which row of which repetition it is.
pub struct ApplicationExport {
    repository: Repository,
    reviewer: User,
    view: String,
    schema: AggregateSchema,
    columns: Vec<ViewColumn>,
    zone: TimeZone,
}

impl ApplicationExport {
    pub async fn of(repository: &Repository, view: &RepositoryView, reviewer: &User) -> laravel::Result<Self> {
        let schema = repository.aggregate_schema().await?;
        let available = ViewColumn::available(&schema);
        let columns = view.columns.shown(&available).into_iter().cloned().collect();

        Ok(Self {
            repository: repository.clone(),
            reviewer: reviewer.clone(),
            view: view.name.clone(),
            schema,
            columns,
            zone: laravel::config().section::<Documents>().time_zone.0.clone(),
        })
    }

    /// What the spreadsheet is saved as: the names of the repository and of the view, and the day.
    pub fn file_name(&self, format: Format) -> String {
        format!(
            "{} {} {}.{}",
            file_safe(&self.repository.name),
            file_safe(&self.view),
            laravel::now().timestamp().to_zoned_datetime(self.zone.clone()).date(),
            format.extension()
        )
    }

    /// Writes the spreadsheet to a temporary file, which has no name: it is gone once it is closed,
    /// whatever happens. None when there are more lines than the format holds.
    pub async fn write(&self, format: Format) -> laravel::Result<Option<File>> {
        match self.written(format).await {
            Ok(file) => Ok(Some(file)),
            Err(error) if matches!(error.downcast_ref(), Some(WriteError::TooLarge)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn written(&self, format: Format) -> laravel::Result<File> {
        let fillables = self.schema.fillable_nodes();
        let fillables: HashMap<&NodeId, &AggregateFillable> =
            fillables.iter().map(|node| (node.fillable.id, node)).collect();
        // Whether a column is in a repetition, whose rows then have lines.
        let has_rows = self.columns.iter().any(|column| match column {
            ViewColumn::Node(id) => fillables[id].fillable.repetition.is_some(),
            _ => false,
        });

        let shown: Vec<&ViewColumn> = self.columns.iter().collect();
        let table = ApplicationTable::new(&self.schema, &shown);

        let title = lang::get!("Applications");
        let header = self.header(&fillables, has_rows);
        let mut writer =
            task::spawn_blocking(move || Writer::new(format, &title, &header, tempfile::tempfile()?)).await??;
        let mut last = None;

        loop {
            let applications = self.page_after(last.as_ref()).await?;
            let mut lines = table.lines(&applications).await?;
            let mut rows = Vec::new();

            for application in &applications {
                let lines = lines.remove(&application.id).unwrap_or_default();
                let mut places = HashMap::new();

                for lines in lines.chunks(LINES_PER_WRITE) {
                    self.add_rows(&mut rows, application, lines, &mut places, &fillables, has_rows);

                    if rows.len() >= LINES_PER_WRITE {
                        writer = written_to(writer, std::mem::take(&mut rows)).await?;
                    }
                }
            }

            writer = written_to(writer, rows).await?;

            let is_last = (applications.len() as u64) < PER_PAGE;
            last = applications.into_iter().next_back();

            if is_last {
                break;
            }
        }

        Ok(task::spawn_blocking(move || writer.finish()).await??)
    }

    /// The applications that follow one in the order of the table. They go by where it was rather
    /// than by how many came before, as others may be submitted meanwhile.
    async fn page_after(&self, last: Option<&Application>) -> laravel::Result<Vec<Application>> {
        let mut applications = self
            .repository
            .applications()
            .filter(Application::submitted_to_team_of(&self.reviewer))
            .with((
                Application::submitted_by,
                Application::team,
                Application::labels.query(RepositoryLabel::in_order_put_on),
            ))
            .order_by(Application::submitted_at.desc())
            .order_by(Application::id.desc())
            .limit(PER_PAGE);

        if let Some((id, submitted_at)) = last.and_then(|last| Some((last.id, last.submitted_at?))) {
            // The first bound is what the index is entered at: without it, each page goes through all
            // those before it.
            applications = applications
                .filter(Application::submitted_at.le(submitted_at))
                .filter(Application::submitted_at.lt(submitted_at) | Application::id.lt(id));
        }

        applications.get().await
    }

    fn header(&self, fillables: &HashMap<&NodeId, &AggregateFillable>, has_rows: bool) -> Vec<String> {
        let mut header = Vec::new();

        for column in &self.columns {
            header.push(match column {
                ViewColumn::Id => lang::get!("ID"),
                ViewColumn::State => lang::get!("State"),
                ViewColumn::SubmittedAt => {
                    let zone = self.zone.iana_name().unwrap_or("UTC");

                    lang::get!("Submitted at (:zone)", zone = zone)
                }
                ViewColumn::SubmittedBy => lang::get!("Submitted by"),
                ViewColumn::Team => lang::get!("Team"),
                ViewColumn::Labels => lang::get!("Labels"),
                ViewColumn::Node(id) => heading(fillables[id]),
            });

            if *column == ViewColumn::Id && has_rows {
                header.push(lang::get!("Repetition"));
                header.push(lang::get!("Entry"));
            }
        }

        header
    }

    /// Adds some of the lines of the application: its own, then those of its rows. `places` counts
    /// the rows of each repetition among those added so far.
    fn add_rows<'a>(
        &self,
        rows: &mut Vec<Vec<Cell>>,
        application: &Application,
        lines: &'a [Line],
        places: &mut HashMap<&'a NodeId, u32>,
        fillables: &HashMap<&NodeId, &AggregateFillable>,
        has_rows: bool,
    ) {
        for line in lines {
            let mut cells = Vec::new();

            for column in &self.columns {
                cells.push(self.cell(column, application, line));

                if *column == ViewColumn::Id && has_rows {
                    cells.extend(match &line.row {
                        Some(row) => {
                            let place = places.entry(&row.repetition).or_default();
                            *place += 1;

                            [
                                Cell::Text(fillables[&row.repetition].fillable.attributes.label.clone()),
                                Cell::Number(f64::from(*place)),
                            ]
                        }
                        None => [Cell::Empty, Cell::Empty],
                    });
                }
            }

            rows.push(cells);
        }
    }

    /// What a line of the application shows in the column. That of a row only repeats the id of its
    /// application, besides what the row answers.
    fn cell(&self, column: &ViewColumn, application: &Application, line: &Line) -> Cell {
        let text = |text: Option<&String>| text.map_or(Cell::Empty, |text| Cell::Text(text.clone()));
        // To the second, which is as far as Excel counts.
        let local = |at: Timestamp| {
            let at = at.to_zoned_datetime(self.zone.clone()).datetime();

            Cell::DateTime(at.date().at(at.hour(), at.minute(), at.second(), 0))
        };

        match column {
            ViewColumn::Id => Cell::Text(application.short_id.to_string()),
            ViewColumn::Node(id) => line.values.get(id).map_or(Cell::Empty, shown),
            _ if line.row.is_some() => Cell::Empty,
            ViewColumn::State => Cell::Text(application.state.name()),
            ViewColumn::SubmittedAt => application.submitted_at.map_or(Cell::Empty, local),
            ViewColumn::SubmittedBy => text(application.submitted_by.as_ref().map(|user| &user.email)),
            ViewColumn::Team => text(application.team.as_ref().map(|team| &team.name)),
            ViewColumn::Labels => listed(application.labels.iter().map(|label| label.name.as_str())),
        }
    }
}

/// The writer once it has the rows. Packing them takes the processor for a while.
async fn written_to(mut writer: Writer<File>, rows: Vec<Vec<Cell>>) -> laravel::Result<Writer<File>> {
    let writer = task::spawn_blocking(move || {
        rows.iter().try_for_each(|row| writer.row(row))?;

        Ok::<_, WriteError>(writer)
    })
    .await??;

    Ok(writer)
}

/// What heads the column of something the form asks or asked for: its label, after those of the
/// sections it is in as in the table, and what its numbers are counted in, which its cells don't say.
fn heading(node: &AggregateFillable) -> String {
    let AggregateFillable { fillable, removed } = node;
    let mut heading = fillable.path.join(" › ");

    if !heading.is_empty() {
        heading.push_str(" › ");
    }
    heading.push_str(&fillable.attributes.label);

    if let Some(unit) = fillable.attributes.kind.unit() {
        heading = format!("{heading} ({})", counted_in(unit));
    }

    match removed {
        true => lang::get!(":column (removed)", column = heading),
        false => heading,
    }
}

fn counted_in(unit: Unit) -> String {
    match unit {
        Unit::Minute => lang::get!("minutes"),
        Unit::Hour => lang::get!("hours"),
        Unit::Day => lang::get!("days"),
        Unit::Week => lang::get!("weeks"),
        Unit::Month => lang::get!("months"),
        Unit::Year => lang::get!("years"),
        Unit::Percent => "%".to_owned(),
        unit => unit.symbol().unwrap_or_default().to_owned(),
    }
}

fn shown(shown: &Shown) -> Cell {
    match shown {
        Shown::Text(text) if text.trim().is_empty() => Cell::Empty,
        Shown::Text(text) => Cell::Text(text.clone()),
        Shown::Integer(number) => Cell::Number(*number as f64),
        Shown::Float(number) => Cell::Number(*number),
        Shown::Date(date) => Cell::Date(*date),
        Shown::DateTime(moment) => Cell::DateTime(*moment),
        Shown::Boolean(boolean) => Cell::Boolean(*boolean),
        Shown::Choice(option) => Cell::Text(option.label.clone()),
        Shown::ChoiceList(options) => listed(options.iter().map(|option| option.label.as_str())),
    }
}

/// Written the same in every language, rather than as a sentence of the reader's. A name that has a
/// comma of its own can't be told from two.
fn listed<'a>(items: impl Iterator<Item = &'a str>) -> Cell {
    let items: Vec<&str> = items.collect();

    match items.is_empty() {
        true => Cell::Empty,
        false => Cell::Text(items.join(", ")),
    }
}
