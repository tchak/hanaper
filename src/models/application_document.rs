use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::config::appearance::{Appearance, Theme};
use crate::config::documents::Documents;
use crate::models::schema::{Audience, Node, NodeKind};
use crate::models::{
    Answers, Application, ApplicationState, ApplicationTransition, Form, Repository, RepositoryLabel, RowId,
};
use crate::pdf::{self, Template};

/// Who a PDF of an application is for, which tells what it shows of the review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reader {
    /// One of its owners, who is told every reason given, but neither who gave it nor the labels.
    Applicant,
    /// A member of the team it was submitted to.
    Reviewer,
}

/// A submitted application as its PDF lays it out, which `resources/pdf/application.typ` reads:
/// what its page shows the reader, and its answers as they are now, written out under the
/// questions they answer as the page's summary writes them. The texts are written in en-GB, and
/// the times in the time zone of `Documents`.
#[derive(Debug, Serialize)]
pub struct ApplicationDocument {
    reader: Reader,
    /// The family of the theme's font.
    font: &'static str,
    id: Uuid,
    repository: String,
    organization: String,
    state: ApplicationState,
    submitted_at: Option<String>,
    /// Who submitted it, for a reviewer.
    submitted_by: Option<String>,
    team: Option<String>,
    /// What its reviewers marked it with, for a reviewer.
    labels: Vec<String>,
    decision: Option<DocumentDecision>,
    /// The pages of the form that the answers show, with the fields for the reviewers only when it
    /// is for one of them.
    pages: Vec<DocumentPage>,
    history: Vec<DocumentTransition>,
    made_at: String,
}

#[derive(Debug, Serialize)]
struct DocumentDecision {
    state: ApplicationState,
    decided_at: String,
    reason: Option<String>,
}

#[derive(Debug, Serialize)]
struct DocumentPage {
    label: String,
    blocks: Vec<Block>,
}

/// What a page or a container shows: a field with its answer, or a container with its own.
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    /// None for a field left blank.
    Field { label: String, answer: Option<String> },
    /// Its number is none when it is for the reviewers only: see `Numbering`.
    Section {
        number: Option<String>,
        label: String,
        blocks: Vec<Block>,
    },
    /// The blocks of each of its live rows, in their order.
    Repetition { label: String, entries: Vec<Vec<Block>> },
    /// The blocks for the reviewers only that follow each other among those for everyone.
    Reviewers { blocks: Vec<Block> },
}

#[derive(Debug, Serialize)]
struct DocumentTransition {
    from_state: ApplicationState,
    to_state: ApplicationState,
    /// Who made it, for a reviewer: the reviewers stay behind their team for an applicant.
    by: Option<String>,
    reason: Option<String>,
    at: String,
}

/// A time as a document writes it, with its time zone: `19 Dec 2026, 14:30 CET`.
const TIME: &str = "%-d %b %Y, %H:%M %Z";

impl ApplicationDocument {
    /// The application, once it is submitted, as the reader is shown it. A draft has none: what
    /// its owners write isn't the application yet.
    pub async fn of(application: &Application, reader: Reader) -> laravel::Result<ApplicationDocument> {
        if application.submitted_at.is_none() {
            return Err(laravel::abort(404));
        }

        let config = laravel::config();
        let zone = &config.section::<Documents>().time_zone.0;
        let written = |at: Timestamp| at.to_zoned_datetime(zone.clone()).strftime(TIME).to_string();

        let mut application = application.clone();
        application
            .load((
                Application::submitted_by,
                Application::team,
                Application::labels.query(RepositoryLabel::in_order_put_on),
            ))
            .await?;

        let mut repository = application.repository().await?;
        repository.load(Repository::organization).await?;

        let schema = application.schema().await?;
        let answers = Answers::main(&application).await?.on(&schema);
        let nodes = match reader {
            Reader::Applicant => schema.for_everyone(),
            Reader::Reviewer => schema.nodes().to_vec(),
        };
        let mut numbering = Numbering::default();
        let pages = nodes
            .iter()
            .filter(|page| answers.is_shown(&page.id, None))
            .map(|page| DocumentPage {
                label: page.attributes.label.clone(),
                blocks: blocks(page, None, &answers, &mut numbering),
            })
            .collect();

        let decision = match application.decided_at {
            Some(decided_at) => Some(DocumentDecision {
                state: application.state,
                decided_at: written(decided_at),
                reason: application.decision_reason().await?,
            }),
            None => None,
        };
        let history = application
            .transitions()
            .with(ApplicationTransition::user)
            .order_by(ApplicationTransition::created_at)
            .get()
            .await?
            .into_iter()
            .map(|transition| DocumentTransition {
                from_state: transition.from_state,
                to_state: transition.to_state,
                by: match reader {
                    Reader::Applicant => None,
                    Reader::Reviewer => transition.user.as_ref().map(|user| user.email.clone()),
                },
                reason: transition.reason,
                at: written(transition.created_at),
            })
            .collect();

        Ok(ApplicationDocument {
            reader,
            font: font_of(config.section::<Appearance>().theme),
            id: application.id,
            repository: repository.name.clone(),
            organization: repository.organization.name.clone(),
            state: application.state,
            submitted_at: application.submitted_at.map(written),
            submitted_by: match reader {
                Reader::Applicant => None,
                Reader::Reviewer => application.submitted_by.as_ref().map(|user| user.email.clone()),
            },
            team: application.team.as_ref().map(|team| team.name.clone()),
            labels: match reader {
                Reader::Applicant => Vec::new(),
                Reader::Reviewer => application.labels.iter().map(|label| label.name.clone()).collect(),
            },
            decision,
            pages,
            history,
            made_at: written(laravel::now().timestamp()),
        })
    }

    /// The PDF of the document.
    pub async fn render(&self) -> laravel::Result<Vec<u8>> {
        pdf::render(Template::APPLICATION, self).await
    }

    /// What the PDF is saved as: the name of the repository and the start of the application's id.
    pub fn file_name(&self) -> String {
        let id = self.id.to_string();

        format!("{} {}.pdf", file_safe(&self.repository), &id[..8])
    }
}

/// Numbers the sections a document shows as the page's summary does, such as `2.1.` for the first
/// section in the second one: from one page to the next, and from 1 again in each row of a
/// repetition. Those for the reviewers only have none, for applicants not to find numbers missing.
#[derive(Default)]
struct Numbering {
    /// The number of the section it is in, if any.
    prefix: String,
    last: usize,
}

impl Numbering {
    fn next(&mut self) -> String {
        self.last += 1;

        format!("{}{}.", self.prefix, self.last)
    }

    fn within(number: &str) -> Numbering {
        Numbering {
            prefix: number.to_owned(),
            last: 0,
        }
    }
}

/// What the page or the container holds, in its order, in the row for a repetition, without what
/// the answers hide nor the notices, which were said to whoever filled the form in.
fn blocks(holder: &Node, row: Option<&RowId>, answers: &Form, numbering: &mut Numbering) -> Vec<Block> {
    let shown: Vec<&Node> = holder
        .children
        .iter()
        .filter(|node| !matches!(node.attributes.kind, NodeKind::Notice { .. }))
        .filter(|node| answers.is_shown(&node.id, row))
        .collect();

    shown
        .chunk_by(|node, next| node.attributes.audience == next.attributes.audience)
        .flat_map(|run| {
            let blocks = run.iter().map(|node| block(node, row, answers, numbering)).collect();

            // What a container for the reviewers holds is for them too, and is told so once.
            match (holder.attributes.audience, run[0].attributes.audience) {
                (Audience::Everyone, Audience::Reviewers) => vec![Block::Reviewers { blocks }],
                _ => blocks,
            }
        })
        .collect()
}

fn block(node: &Node, row: Option<&RowId>, answers: &Form, numbering: &mut Numbering) -> Block {
    let label = node.attributes.label.clone();

    match &node.attributes.kind {
        NodeKind::Section => {
            let number = (node.attributes.audience == Audience::Everyone).then(|| numbering.next());
            let mut inside = Numbering::within(number.as_deref().unwrap_or_default());

            Block::Section {
                number,
                label,
                blocks: blocks(node, row, answers, &mut inside),
            }
        }
        NodeKind::Repetition => Block::Repetition {
            label,
            entries: answers
                .rows(&node.id)
                .iter()
                .map(|row| blocks(node, Some(row), answers, &mut Numbering::default()))
                .collect(),
        },
        kind => Block::Field {
            label,
            answer: answers
                .value(&node.id, row)
                .and_then(|shown| shown.written(kind.unit())),
        },
    }
}

fn font_of(theme: Theme) -> &'static str {
    match theme {
        Theme::Default => "Instrument Sans",
        Theme::France => "Public Sans",
    }
}

/// The name without what a file system or a header could choke on.
fn file_safe(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            character if character.is_control() => ' ',
            character => character,
        })
        .collect();

    safe.trim().chars().take(80).collect()
}
