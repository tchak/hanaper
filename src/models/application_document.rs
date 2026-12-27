use laravel::lang;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::appearance::{Appearance, Theme};
use crate::config::documents::Documents;
use crate::language::Language;
use crate::models::schema::{Audience, Node, NodeKind};
use crate::models::{
    Answers, Application, ApplicationState, Form, HistoryEntry, HistoryEvent, Repository, RepositoryLabel, RowId,
    Schema,
};
use crate::pdf::{self, Template};
use crate::text::file_safe;

/// Who a PDF of an application is for, which tells what it shows of the review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reader {
    /// One of its owners, who is told every reason given, but neither who gave it nor the labels.
    Applicant,
    /// A member of the team it was submitted to.
    Reviewer,
}

impl Reader {
    /// Whether what is for the audience is for them.
    pub fn reads(self, audience: Audience) -> bool {
        self == Reader::Reviewer || audience == Audience::Everyone
    }

    /// The pages of the form, with the nodes that are for them.
    pub fn pages_of(self, schema: &Schema) -> Vec<Node> {
        match self {
            Reader::Applicant => schema.for_everyone(),
            Reader::Reviewer => schema.nodes().to_vec(),
        }
    }
}

/// A submitted application as its PDF lays it out, which `resources/pdf/application.typ` reads:
/// what its page shows the reader, and its answers as they are now, written out under the
/// questions they answer as the page's summary writes them. It is in the language of the request,
/// with the times in the time zone of `Documents`.
#[derive(Debug, Serialize)]
pub struct ApplicationDocument {
    language: DocumentLanguage,
    /// What the template says itself.
    wording: Value,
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
    history: Vec<DocumentEntry>,
    made: String,
}

/// The language as Typst takes it, which hyphenates and tells screen readers by it.
#[derive(Debug, Serialize)]
struct DocumentLanguage {
    code: String,
    region: Option<String>,
}

#[derive(Debug, Serialize)]
struct DocumentDecision {
    /// What was decided and when: `Approved on 19 Dec 2026, 14:30 CET`.
    headline: String,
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
    Field {
        label: String,
        answer: Option<String>,
    },
    /// Its number is none when it is for the reviewers only: see `Numbering`.
    Section {
        number: Option<String>,
        label: String,
        blocks: Vec<Block>,
    },
    /// The blocks of each of its live rows, in their order.
    Repetition {
        label: String,
        entries: Vec<Vec<Block>>,
    },
    FieldSet {
        label: String,
        blocks: Vec<Block>,
    },
    /// The blocks for the reviewers only that follow each other among those for everyone.
    Reviewers {
        blocks: Vec<Block>,
    },
}

#[derive(Debug, Serialize)]
struct DocumentEntry {
    #[serde(flatten)]
    event: HistoryEvent,
    /// Who did it, if the reader is told.
    by: Option<String>,
    at: String,
}

impl ApplicationDocument {
    /// The application, once it is submitted, as the reader is shown it. A draft has none: what
    /// its owners write isn't the application yet.
    pub async fn of(application: &Application, reader: Reader) -> laravel::Result<ApplicationDocument> {
        if application.submitted_at.is_none() {
            return Err(laravel::abort(404));
        }

        let config = laravel::config();
        let zone = &config.section::<Documents>().time_zone.0;
        let language = Language::current();
        // A time with its time zone: `19 Dec 2026, 14:30 CET`.
        let written = |at: Timestamp| {
            let at = at.to_zoned_datetime(zone.clone());

            format!("{} {}", language.date_time(at.datetime()), at.strftime("%Z"))
        };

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
        let nodes = reader.pages_of(&schema);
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
                headline: decided(application.state, &written(decided_at)),
                reason: application.decision_reason().await?,
            }),
            None => None,
        };
        let history = application
            .history(reader)
            .await?
            .into_iter()
            .map(|HistoryEntry { event, user, at, .. }| DocumentEntry {
                event,
                by: user,
                at: written(at),
            })
            .collect();

        Ok(ApplicationDocument {
            language: DocumentLanguage {
                code: language.code().to_owned(),
                region: language.region().map(ToOwned::to_owned),
            },
            wording: wording(),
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
            made: lang::get!("Made on :date", date = written(laravel::now().timestamp())),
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
        NodeKind::FieldSet => Block::FieldSet {
            label,
            blocks: blocks(node, row, answers, numbering),
        },
        kind => Block::Field {
            label,
            answer: answers
                .value(&node.id, row)
                .and_then(|shown| shown.written(kind.unit())),
        },
    }
}

/// What was decided on an application, and when. Only the states a decision leads to have a date.
fn decided(state: ApplicationState, at: &str) -> String {
    match state {
        ApplicationState::Approved => lang::get!("Approved on :date", date = at),
        ApplicationState::Rejected => lang::get!("Rejected on :date", date = at),
        ApplicationState::Dismissed => lang::get!("Dismissed on :date", date = at),
        _ => at.to_owned(),
    }
}

/// What the template says itself, by the names it has there. It fills in the placeholders that are
/// left, which only it knows.
fn wording() -> Value {
    json!({
        "states": {
            "draft": ApplicationState::Draft.name(),
            "submitted": ApplicationState::Submitted.name(),
            "under_review": ApplicationState::UnderReview.name(),
            "approved": ApplicationState::Approved.name(),
            "rejected": ApplicationState::Rejected.name(),
            "dismissed": ApplicationState::Dismissed.name(),
        },
        "id": lang::get!("ID"),
        "state": lang::get!("State"),
        "submitted_on": lang::get!("Submitted on"),
        "submitted_by": lang::get!("Submitted by"),
        "team": lang::get!("Team"),
        "labels": lang::get!("Labels"),
        "page": lang::get!("Page :page of :total"),
        "not_answered": lang::get!("Not answered"),
        "no_entries": lang::get!("No entries."),
        "entry": lang::get!("Entry :number of :total"),
        "reviewers_only": lang::get!("Reviewers only"),
        "hidden_from_applicant": lang::get!("The applicant doesn't see this."),
        "nothing_to_answer": lang::get!("The form has nothing to answer."),
        "history": lang::get!("History"),
        "automatically": lang::get!("Automatically"),
        "corrected": lang::get!("Answers corrected"),
        "corrected_by_reviewer": lang::get!("Answers corrected by a reviewer"),
        "sent_to_team": lang::get!("The application went to the :team team."),
        "reviewed": lang::get!("Fields for reviewers only answered"),
        "moved": lang::get!("Moved to another team"),
        "automatic_routing": lang::get!("Back to automatic routing"),
        "move_undone": lang::get!("Move undone"),
        "deleted_team": lang::get!("Deleted team"),
    })
}

fn font_of(theme: Theme) -> &'static str {
    match theme {
        Theme::Default => "Instrument Sans",
        Theme::France => "Public Sans",
    }
}
