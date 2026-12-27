use std::collections::HashSet;
use std::fmt;

use laravel::db;
use laravel::lang;
use laravel::model::{BelongsTo, create, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::schema::{AggregateSchema, NodeId};
use crate::models::{Repository, User};

/// How a reviewer set up the table of a repository's applications. A reviewer has several views
/// of a repository, each under a name, and always at least one.
#[model]
pub struct RepositoryView {
    pub id: Uuid,
    pub repository_id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub columns: ViewColumns,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub repository: BelongsTo<Repository>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl RepositoryView {
    /// How many views a reviewer has of a repository at most.
    pub const LIMIT: usize = 20;

    /// The views the reviewer has of the repository, in the order they added them. A reviewer who
    /// has none yet is given the one they all start from.
    pub async fn of(repository: &Repository, reviewer: &User) -> laravel::Result<Vec<RepositoryView>> {
        let views = Self::kept(repository, reviewer).get().await?;

        if !views.is_empty() {
            return Ok(views);
        }

        db::transaction(async |_| {
            // Another request may be giving the reviewer their first view: it is done past here.
            reviewer.locked().await?;

            let views = Self::kept(repository, reviewer).get().await?;

            if !views.is_empty() {
                return Ok(views);
            }

            // Named in the language of the reviewer, whose view it is.
            Ok(vec![Self::add(repository, reviewer, &lang::get!("Submitted")).await?])
        })
        .await
    }

    /// A new view of the repository for the reviewer, which shows the columns they all start from.
    pub async fn add(repository: &Repository, reviewer: &User, name: &str) -> laravel::Result<RepositoryView> {
        let columns = ViewColumns::default();

        create!(RepositoryView {
            repository,
            user: reviewer,
            name,
            columns
        })
        .await
    }

    /// Deletes the view, unless it is the last one its reviewer has of the repository.
    pub async fn delete_unless_last(self, reviewer: &User) -> laravel::Result<()> {
        db::transaction(async |_| {
            reviewer.locked().await?;

            let last = !RepositoryView::query()
                .filter(RepositoryView::repository_id.eq(self.repository_id))
                .filter(RepositoryView::user_id.eq(self.user_id))
                .filter(RepositoryView::id.ne(self.id))
                .exists()
                .await?;

            if last {
                return Err(laravel::abort_with(
                    409,
                    lang::get!("This is your only view of the repository, which keeps at least one."),
                ));
            }

            self.delete().await
        })
        .await
    }

    fn kept(repository: &Repository, reviewer: &User) -> db::Builder<RepositoryView> {
        RepositoryView::query()
            .filter(RepositoryView::repository_id.eq(repository.id))
            .filter(RepositoryView::user_id.eq(reviewer.id))
            .order_by(RepositoryView::created_at)
            .order_by(RepositoryView::id)
    }
}

/// A column of the applications table: one of those every application has something for, or what
/// a node of the repository's form asks for. Written as a string, `node:` followed by the node's
/// id for the latter.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum ViewColumn {
    Id,
    State,
    SubmittedAt,
    SubmittedBy,
    Team,
    Labels,
    Node(NodeId),
}

impl ViewColumn {
    const FIXED: [ViewColumn; 6] = [
        ViewColumn::Id,
        ViewColumn::State,
        ViewColumn::SubmittedAt,
        ViewColumn::SubmittedBy,
        ViewColumn::Team,
        ViewColumn::Labels,
    ];

    /// The columns the table of a repository's applications has, in its order: the fixed ones,
    /// then what the forms the applications answer ask for.
    pub fn available(schema: &AggregateSchema) -> Vec<ViewColumn> {
        let nodes = schema
            .fillable_nodes()
            .into_iter()
            .map(|node| ViewColumn::Node(node.fillable.id.clone()));

        Self::FIXED.into_iter().chain(nodes).collect()
    }

    /// The identifier is what names a row, so every view shows it.
    fn is_always_shown(&self) -> bool {
        *self == ViewColumn::Id
    }
}

impl fmt::Display for ViewColumn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ViewColumn::Id => formatter.write_str("id"),
            ViewColumn::State => formatter.write_str("state"),
            ViewColumn::SubmittedAt => formatter.write_str("submitted_at"),
            ViewColumn::SubmittedBy => formatter.write_str("submitted_by"),
            ViewColumn::Team => formatter.write_str("team"),
            ViewColumn::Labels => formatter.write_str("labels"),
            ViewColumn::Node(id) => write!(formatter, "node:{id}"),
        }
    }
}

impl From<ViewColumn> for String {
    fn from(column: ViewColumn) -> Self {
        column.to_string()
    }
}

impl TryFrom<String> for ViewColumn {
    type Error = String;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Ok(match name.as_str() {
            "id" => ViewColumn::Id,
            "state" => ViewColumn::State,
            "submitted_at" => ViewColumn::SubmittedAt,
            "submitted_by" => ViewColumn::SubmittedBy,
            "team" => ViewColumn::Team,
            "labels" => ViewColumn::Labels,
            _ => match name.strip_prefix("node:") {
                Some(id) => ViewColumn::Node(NodeId::from(id.to_owned())),
                None => return Err(format!("`{name}` names no column of the applications table.")),
            },
        })
    }
}

/// The columns a view shows of the applications table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(transparent)]
pub struct ViewColumns(Vec<ViewColumn>);

impl ViewColumns {
    /// The columns asked for by name among those the table has, with the ones every view shows.
    /// None when the table doesn't have one of them.
    pub fn chosen(names: &[String], available: &[ViewColumn]) -> Option<Self> {
        let asked = names
            .iter()
            .map(|name| ViewColumn::try_from(name.clone()))
            .collect::<Result<HashSet<_>, _>>()
            .ok()?;

        let table: HashSet<&ViewColumn> = available.iter().collect();

        if asked.iter().any(|column| !table.contains(column)) {
            return None;
        }

        let columns = available
            .iter()
            .filter(|column| column.is_always_shown() || asked.contains(column))
            .cloned()
            .collect();

        Some(Self(columns))
    }

    /// The columns to show of those the table has, in the table's order. A draft that was never
    /// published loses the columns of the nodes it removes, which the views that showed them
    /// still hold.
    pub fn shown<'a>(&self, available: &'a [ViewColumn]) -> Vec<&'a ViewColumn> {
        let held: HashSet<&ViewColumn> = self.0.iter().collect();

        available.iter().filter(|column| held.contains(column)).collect()
    }
}

impl Default for ViewColumns {
    /// What a new view shows.
    fn default() -> Self {
        Self(vec![
            ViewColumn::Id,
            ViewColumn::State,
            ViewColumn::SubmittedAt,
            ViewColumn::SubmittedBy,
            ViewColumn::Labels,
        ])
    }
}
