use std::collections::HashSet;

use laravel::db::{self, Condition};
use laravel::lang;
use laravel::model::{BelongsTo, create, model, update};
use laravel::prelude::*;
use laravel::str::{Str, Uuid};
use laravel::time::Timestamp;
use laravel::validation::{Field, Message, RuleError, ValidationRule};
use serde::{Deserialize, Serialize};

use crate::models::{Organization, Repository};

/// A repository's draft path becomes its canonical one when it is published. From then on it can
/// have alternative paths, which are active, lead to the canonical one and can replace it. An
/// alternative that is released stays with the organization, attached to no repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryPathState {
    Draft,
    Canonical,
    Active,
    Released,
}

/// What a start link ends with. A slug is unique across the application. Once a published
/// repository has held it, it never leaves the organization, so a link never ends up leading to
/// someone else's repository.
#[model]
pub struct RepositoryPath {
    pub id: Uuid,
    pub organization_id: Uuid,
    /// None once the path is released.
    pub repository_id: Option<Uuid>,
    pub slug: String,
    pub state: RepositoryPathState,
    /// Whether a published repository has held the path, which then stays with its organization.
    /// It can be a draft's again: one that took back a path the organization released.
    #[default]
    pub published: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub organization: BelongsTo<Organization>,
    #[belongs_to]
    pub repository: BelongsTo<Option<Repository>>,
}

impl RepositoryPath {
    pub const MAX_LENGTH: usize = 100;

    /// Its canonical path included.
    pub const MAX_PER_REPOSITORY: u64 = 20;

    const SUGGESTION_BATCH: usize = 20;

    /// Lowercase letters and digits, in words separated by single hyphens.
    pub fn is_slug(value: &str) -> bool {
        value.len() <= Self::MAX_LENGTH
            && value.split('-').all(|word| {
                !word.is_empty()
                    && word
                        .chars()
                        .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit())
            })
    }

    /// The path a start link names, with the repository that holds it. A released path leads nowhere.
    pub async fn find_held(slug: &str) -> laravel::Result<RepositoryPath> {
        RepositoryPath::query()
            .filter(RepositoryPath::slug.eq(slug))
            .filter(RepositoryPath::state.ne(RepositoryPathState::Released))
            .with(RepositoryPath::repository)
            .first_or_fail()
            .await
    }

    /// The repository that holds the path, as `find_held` read it, after the path: it is gone when
    /// it was deleted in between, and the path leads nowhere then, as one that is released.
    pub fn holder(&self) -> laravel::Result<&Repository> {
        self.repository.as_ref().or_abort(404)
    }

    /// Whether a repository of the organization can take the slug: no path has it yet, or the
    /// organization released the one that does. So can `holder`, whose draft path has it already.
    pub async fn is_available(slug: &str, organization_id: Uuid, holder: Option<&Repository>) -> laravel::Result<bool> {
        let path = RepositoryPath::first_where(RepositoryPath::slug.eq(slug)).await?;

        Ok(match path {
            None => Self::is_slug(slug),
            Some(path) => path.is_released_by(organization_id) || holder.is_some_and(|holder| path.is_draft_of(holder)),
        })
    }

    /// The slug of the name if it is available, and otherwise the first available one that
    /// numbering it gives.
    pub async fn suggest(name: &str, organization_id: Uuid) -> laravel::Result<String> {
        let slug = name.slug();
        // Leaves room for the number.
        let base: String = slug.chars().take(Self::MAX_LENGTH - 8).collect();
        let base = base.trim_matches('-');
        let base = if Self::is_slug(base) { base } else { "repository" };

        let mut candidates = (1..).map(|number| match number {
            1 => base.to_owned(),
            _ => format!("{base}-{number}"),
        });

        // Looked up by name, a few at a time: every slug that starts like the base would be a
        // large share of the table for a short one.
        loop {
            let batch: Vec<String> = candidates.by_ref().take(Self::SUGGESTION_BATCH).collect();

            let taken: HashSet<String> = RepositoryPath::query()
                .filter(RepositoryPath::slug.is_in(batch.iter().cloned()))
                .filter(!Self::can_be_taken_by(organization_id))
                .pluck(RepositoryPath::slug)
                .await?
                .into_iter()
                .collect();

            if let Some(suggestion) = batch.into_iter().find(|candidate| !taken.contains(candidate)) {
                return Ok(suggestion);
            }
        }
    }

    /// Gives the slug to the repository, in the given state. A path its organization released is
    /// taken back; any other slug has to be new, which the unique index has the last word on.
    pub async fn attach(repository: &Repository, slug: &str, state: RepositoryPathState) -> laravel::Result<Self> {
        let released = RepositoryPath::query()
            .filter(RepositoryPath::slug.eq(slug))
            .filter(RepositoryPath::organization_id.eq(repository.organization_id))
            .filter(RepositoryPath::state.eq(RepositoryPathState::Released))
            .lock_for_update()
            .first()
            .await?;

        let attached = match released {
            Some(mut path) => update!(path { repository, state }).await.map(|_| path),
            None => {
                create!(RepositoryPath {
                    organization_id: repository.organization_id,
                    repository,
                    slug,
                    state,
                    published: state != RepositoryPathState::Draft,
                })
                .await
            }
        };

        attached.map_err(|error| {
            if db::is_unique_violation(&error) {
                laravel::abort_with(409, lang::get!("This path is already taken."))
            } else {
                error
            }
        })
    }

    /// Takes the path from its repository. One that a published repository has held stays with
    /// the organization, released: it leads nowhere and only its repositories can take it back.
    /// A draft's path that was never published is deleted, and its slug is free again.
    pub async fn let_go(mut self) -> laravel::Result<()> {
        if !self.published {
            return self.delete().await;
        }

        update!(self {
            repository_id: None::<Uuid>,
            state: RepositoryPathState::Released,
        })
        .await
    }

    /// An alternative path: one that leads to the repository's canonical path.
    pub fn is_alternative(&self) -> bool {
        self.state == RepositoryPathState::Active
    }

    fn is_released_by(&self, organization_id: Uuid) -> bool {
        self.state == RepositoryPathState::Released && self.organization_id == organization_id
    }

    /// The paths a repository of the organization can take: those the organization released.
    fn can_be_taken_by(organization_id: Uuid) -> Condition {
        RepositoryPath::state.eq(RepositoryPathState::Released) & RepositoryPath::organization_id.eq(organization_id)
    }

    fn is_draft_of(&self, repository: &Repository) -> bool {
        self.state == RepositoryPathState::Draft && self.repository_id == Some(repository.id)
    }
}

/// Checks that a field is written the way a path's slug has to be.
pub struct Slug;

impl ValidationRule for Slug {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(value) if !RepositoryPath::is_slug(value) => Err(field.reject(
                Message::new(
                    "The :attribute may only contain lowercase letters and digits, in words separated by single hyphens, and at most :max characters.",
                )
                .with("max", RepositoryPath::MAX_LENGTH.to_string()),
            )),
            _ => Ok(()),
        }
    }
}

/// Checks that a repository of the organization can take the path. Says nothing of one that isn't
/// written the way a slug has to be, which `Slug` is there to tell.
pub struct Untaken {
    pub organization_id: Uuid,
    /// The draft whose path is being changed, which may keep the one it has.
    pub holder: Option<Repository>,
}

impl ValidationRule for Untaken {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let slug = field.value.and_then(|value| value.as_str());

        let Some(slug) = slug.filter(|slug| RepositoryPath::is_slug(slug)) else {
            return Ok(());
        };

        match RepositoryPath::is_available(slug, self.organization_id, self.holder.as_ref()).await? {
            true => Ok(()),
            false => Err(field.reject("This :attribute is already taken.")),
        }
    }
}
