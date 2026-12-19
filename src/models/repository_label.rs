use laravel::db;
use laravel::model::{BelongsTo, BelongsToMany, Faker, IntoCreate, create, factory, join_row, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Application, Repository};

/// The palette a label's colour is taken from, which the interface gives a tone of its own in
/// every theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LabelColor {
    Gray,
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
}

/// What the reviewers of a repository mark its applications with, such as "Urgent" or "Needs a
/// second look". Its managers keep the list; applicants never see it.
#[model]
pub struct RepositoryLabel {
    pub id: Uuid,
    pub repository_id: Uuid,
    pub name: String,
    pub color: LabelColor,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub repository: BelongsTo<Repository>,
    #[belongs_to_many]
    pub applications: BelongsToMany<Application, ApplicationLabel>,
}

/// A label put on an application, and when.
#[join_row(table = "application_repository_label")]
pub struct ApplicationLabel {
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl RepositoryLabel {
    /// How many labels a repository has at most.
    pub const LIMIT: usize = 50;

    /// The labels in the order they were added to their repository.
    pub fn in_order(labels: db::Builder<RepositoryLabel>) -> db::Builder<RepositoryLabel> {
        labels
            .order_by(RepositoryLabel::created_at)
            .order_by(RepositoryLabel::id)
    }

    /// The labels of an application in the order they were put on it. Those put on together come
    /// in the order of their repository.
    pub fn in_order_put_on(labels: db::Builder<RepositoryLabel>) -> db::Builder<RepositoryLabel> {
        RepositoryLabel::in_order(labels.order_by(ApplicationLabel::created_at))
    }

    /// Whether a label of the repository other than `renamed` has the name, whatever its case.
    pub async fn is_taken(
        repository: &Repository,
        name: &str,
        renamed: Option<&RepositoryLabel>,
    ) -> laravel::Result<bool> {
        let name = name.to_lowercase();
        let mut others = repository.labels();

        if let Some(renamed) = renamed {
            others = others.filter(RepositoryLabel::id.ne(renamed.id));
        }

        let names = others.pluck(RepositoryLabel::name).await?;

        Ok(names.iter().any(|other| other.to_lowercase() == name))
    }
}

#[factory(RepositoryLabel)]
pub struct RepositoryLabelFactory;

impl RepositoryLabelFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<RepositoryLabel> {
        create!(RepositoryLabel {
            repository: Repository::factory(),
            name: fake.unique().word(),
            color: LabelColor::Blue,
        })
    }
}
