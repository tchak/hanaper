use std::collections::{HashMap, HashSet};

use laravel::db::{self, Condition};
use laravel::errors::Status;
use laravel::model::{BelongsTo, create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::schema::{ChoiceOption, ChoiceOptions, OptionId};
use crate::models::{Repository, Schema};

/// The options of a choice that has more of them than its schema lists, which only names the
/// set. A set starts as an import, which a choice takes within a day or never. It is then changed
/// in place for as long as only the draft names it, and left as it is once a revision that names
/// it is published: what changes its options from then on changes a copy.
#[model]
pub struct OptionSet {
    pub id: Uuid,
    pub repository_id: Uuid,
    /// When a choice took the set. An import no choice took yet has none.
    pub taken_at: Option<Timestamp>,
    /// When a revision that names the set was first published.
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub repository: BelongsTo<Repository>,
}

/// An option as an import brings it: what applicants read, and what the option is known by
/// outside the form, if anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedOption {
    pub label: String,
    pub value: Option<String>,
}

/// The import a choice takes its options from, and what becomes of those it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Import {
    pub set: Uuid,
    pub mode: ImportMode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ImportMode {
    /// The options become those of the import. Those it has already keep their ids.
    #[default]
    Replace,
    /// The options of the import that the choice doesn't have yet come after those it has.
    Add,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Status)]
pub enum ImportError {
    #[error("An import needs at least one option.")]
    #[status(422)]
    NoOptions,
    #[error("A choice can have {max} options.", max = OptionSet::MAX_OPTIONS)]
    #[status(422)]
    TooManyOptions,
    #[error("The imported list is no longer there. Import it again.")]
    #[status(422)]
    Gone,
}

/// A row of `option_set_options` to add.
struct NewOption<'a> {
    option_set_id: Uuid,
    position: i32,
    id: Option<&'a str>,
    label: &'a str,
    value: Option<&'a str>,
    search: String,
}

impl OptionSet {
    pub const MAX_OPTIONS: usize = 50_000;

    /// How long an import waits for a choice to take it.
    const IMPORT_HOURS: i64 = 24;

    /// How many options are added at once: each takes six of the parameters a query can have.
    const BATCH: usize = 10_000;

    /// Keeps the options for a choice of the repository's form to take. They are told apart by
    /// their labels, and by their values for those that have one.
    pub async fn import(repository: &Repository, options: &[ImportedOption]) -> laravel::Result<OptionSet> {
        if options.is_empty() {
            return Err(ImportError::NoOptions.into());
        }

        if options.len() > Self::MAX_OPTIONS {
            return Err(ImportError::TooManyOptions.into());
        }

        let options: Vec<ChoiceOption> = options
            .iter()
            .map(|option| ChoiceOption {
                id: OptionId::default(),
                label: option.label.clone(),
                value: option.value.clone(),
            })
            .collect();

        db::transaction(async |_| {
            let set = create!(OptionSet {
                repository_id: repository.id
            })
            .await?;

            set.append(&options).await?;

            Ok(set)
        })
        .await
    }

    /// The imports no choice took in time, which none will.
    pub fn is_abandoned() -> Condition {
        let imported_before = laravel::now().minus(Self::IMPORT_HOURS.hours()).timestamp();

        OptionSet::taken_at.is_null() & OptionSet::created_at.lt(imported_before)
    }

    /// The options of the set, in order. Those of an import have no id yet.
    pub async fn options(&self) -> laravel::Result<Vec<ChoiceOption>> {
        db::query!(
            "SELECT coalesce(id, '') AS id, label, value FROM option_set_options \
             WHERE option_set_id = {self.id} ORDER BY position"
        )
        .select_as()
        .await
    }

    /// Leaves the sets as they are from now on: a revision that names them was published.
    pub(super) async fn freeze(sets: HashSet<Uuid>, published_at: Timestamp) -> laravel::Result<()> {
        if sets.is_empty() {
            return Ok(());
        }

        let unpublished = OptionSet::query().filter(OptionSet::id.is_in(sets) & OptionSet::published_at.is_null());

        update!(unpublished { published_at }).await?;

        Ok(())
    }

    /// Deletes those of the sets that only the draft named, which no longer does.
    pub(super) async fn drop_unpublished(sets: Vec<Uuid>) -> laravel::Result<()> {
        if sets.is_empty() {
            return Ok(());
        }

        OptionSet::query()
            .filter(OptionSet::id.is_in(sets) & OptionSet::published_at.is_null())
            .delete()
            .await?;

        Ok(())
    }

    /// Has the set keep the options and nothing else, as those of a choice, which names it from
    /// now on.
    async fn hold(mut self, options: &[ChoiceOption]) -> laravel::Result<ChoiceOptions> {
        db::query!("DELETE FROM option_set_options WHERE option_set_id = {self.id}")
            .delete()
            .await?;

        self.append(options).await?;

        if self.taken_at.is_none() {
            let taken_at: Timestamp = laravel::now().into();

            update!(self { taken_at }).await?;
        }

        Ok(ChoiceOptions::OptionSet { option_set_id: self.id })
    }

    /// Adds the options after those the set has.
    async fn append(&self, options: &[ChoiceOption]) -> laravel::Result<()> {
        let next = db::query!("SELECT max(position) + 1 FROM option_set_options WHERE option_set_id = {self.id}")
            .scalar::<Option<i32>>()
            .await?
            .flatten()
            .unwrap_or(0);

        let rows: Vec<NewOption> = (next..)
            .zip(options)
            .map(|(position, option)| NewOption {
                option_set_id: self.id,
                position,
                id: Some(option.id.as_str()).filter(|id| !id.is_empty()),
                label: &option.label,
                value: option.value.as_deref(),
                search: search_key(&option.label),
            })
            .collect();

        for batch in rows.chunks(Self::BATCH) {
            db::query!(
                "INSERT INTO option_set_options (option_set_id, position, id, label, value, search) \
                 VALUES {...batch(option_set_id, position, id, label, value, search)}"
            )
            .insert()
            .await?;
        }

        Ok(())
    }

    /// Adds to the set those of the imported options that it doesn't have, which get their ids
    /// from the schema. A set that was published is left as it is: a copy takes them.
    async fn extend(
        self,
        schema: &mut Schema,
        had: &[ChoiceOption],
        imported: Vec<ChoiceOption>,
    ) -> laravel::Result<ChoiceOptions> {
        let mut added = added(had, imported);

        if had.len() + added.len() > Self::MAX_OPTIONS {
            return Err(ImportError::TooManyOptions.into());
        }

        schema.identify(&mut added)?;

        let set = match self.published_at {
            Some(_) => self.fork().await?,
            None => self,
        };

        set.append(&added).await?;

        Ok(ChoiceOptions::OptionSet { option_set_id: set.id })
    }

    /// A copy of the set to change, for a set that was published.
    async fn fork(&self) -> laravel::Result<OptionSet> {
        let taken_at: Timestamp = laravel::now().into();
        let fork = create!(OptionSet {
            repository_id: self.repository_id,
            taken_at,
        })
        .await?;

        db::query!(
            "INSERT INTO option_set_options (option_set_id, position, id, label, value, search) \
             SELECT {fork.id}, position, id, label, value, search FROM option_set_options \
             WHERE option_set_id = {self.id}"
        )
        .insert()
        .await?;

        Ok(fork)
    }
}

impl Import {
    /// Has a choice of the repository's form take the import, and tells the options it goes by
    /// from then on, given those it had: it lists them itself until they are more than a schema
    /// lists, and an option set keeps them from then on, however many are left. Those that are
    /// new to a set get their ids from the schema.
    pub(super) async fn take(
        &self,
        repository: &Repository,
        schema: &mut Schema,
        current: Option<ChoiceOptions>,
    ) -> laravel::Result<ChoiceOptions> {
        let import = OptionSet::query()
            .filter(OptionSet::id.eq(self.set) & OptionSet::repository_id.eq(repository.id))
            .filter(OptionSet::taken_at.is_null())
            .first()
            .await?
            .ok_or(ImportError::Gone)?;
        let imported = import.options().await?;

        let (had, kept) = match current {
            None => (Vec::new(), None),
            Some(ChoiceOptions::Inline { items }) => (items, None),
            Some(ChoiceOptions::OptionSet { option_set_id }) => {
                let set = OptionSet::find_or_fail(option_set_id).await?;

                (set.options().await?, Some(set))
            }
        };

        let is_listed = kept.is_none();
        let mut options = match (self.mode, kept) {
            (ImportMode::Replace, _) => replaced(&had, imported),
            (ImportMode::Add, None) => {
                let added = added(&had, imported);

                [had, added].concat()
            }
            (ImportMode::Add, Some(set)) => {
                import.delete().await?;

                return set.extend(schema, &had, imported).await;
            }
        };

        if is_listed && options.len() <= Schema::MAX_INLINE_OPTIONS {
            import.delete().await?;

            return Ok(ChoiceOptions::Inline { items: options });
        }

        if options.len() > OptionSet::MAX_OPTIONS {
            return Err(ImportError::TooManyOptions.into());
        }

        // The import becomes the set of the choice. One it had is left to the revision that was
        // published with it, or dropped once the draft no longer names it.
        schema.identify(&mut options)?;

        import.hold(&options).await
    }
}

/// The options of an import as a choice that had others takes them in their place. Each is the
/// option the choice had under the same value or, failing that, under the same label: it keeps
/// its id, and the rest is as the import has it. An import that has no value at all says nothing
/// of the values, which the options then keep.
fn replaced(had: &[ChoiceOption], imported: Vec<ChoiceOption>) -> Vec<ChoiceOption> {
    let has_values = imported.iter().any(|option| option.value.is_some());
    let by_value: HashMap<&str, &ChoiceOption> = had
        .iter()
        .filter_map(|option| Some((option.value.as_deref()?, option)))
        .collect();
    let by_label: HashMap<&str, &ChoiceOption> = had.iter().map(|option| (option.label.as_str(), option)).collect();

    let mut matched: Vec<Option<&ChoiceOption>> = imported
        .iter()
        .map(|option| by_value.get(option.value.as_deref()?).copied())
        .collect();
    let mut taken: HashSet<&OptionId> = matched.iter().flatten().map(|option| &option.id).collect();

    for (option, matched) in imported.iter().zip(&mut matched) {
        if matched.is_none()
            && let Some(same) = by_label.get(option.label.as_str())
            && taken.insert(&same.id)
        {
            *matched = Some(same);
        }
    }

    let matched: Vec<Option<ChoiceOption>> = matched.into_iter().map(Option::<&ChoiceOption>::cloned).collect();

    imported
        .into_iter()
        .zip(matched)
        .map(|(option, matched)| match matched {
            None => option,
            Some(same) => ChoiceOption {
                id: same.id,
                label: option.label,
                value: if has_values { option.value } else { same.value },
            },
        })
        .collect()
}

/// The options of an import that a choice doesn't have yet, under their value or their label.
fn added(had: &[ChoiceOption], imported: Vec<ChoiceOption>) -> Vec<ChoiceOption> {
    let labels: HashSet<&str> = had.iter().map(|option| option.label.as_str()).collect();
    let values: HashSet<&str> = had.iter().filter_map(|option| option.value.as_deref()).collect();

    imported
        .into_iter()
        .filter(|option| !labels.contains(option.label.as_str()))
        .filter(|option| !option.value.as_deref().is_some_and(|value| values.contains(value)))
        .collect()
}

/// The label as it is searched: without accents or capitals.
fn search_key(label: &str) -> String {
    label.ascii().to_lowercase()
}
