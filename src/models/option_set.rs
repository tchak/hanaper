mod reader;
mod sheet;

use std::collections::{HashMap, HashSet};

use laravel::db::{self, Condition};
use laravel::errors::Status;
use laravel::model::{BelongsTo, create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::schema::SchemaError;
use crate::models::schema::condition::SetOption;
use crate::models::schema::{
    ChoiceOption, ChoiceOptions, NodeId, OptionChange, OptionChanges, OptionId, PropertyChange, SchemaDiff, Values,
};
use crate::models::{Repository, Schema};

pub use reader::{Columns, LineProblem, ReadError, Table, listed};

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

/// What the form of a choice changes of the options an option set keeps for it, one at a time:
/// those it gives another label or another value, as they are from then on, and those it removes.
/// A value left blank is none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetEdits {
    pub changed: Vec<ChoiceOption>,
    pub removed: Vec<OptionId>,
}

/// What the form of a choice says of its options: those it lists, when it lists any, the import
/// it takes them from, if it takes one, and what it changes of those an option set keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormOptions {
    pub listed: Option<Vec<ChoiceOption>>,
    pub import: Option<Import>,
    pub edits: SetEdits,
}

/// Some of the options of a choice, and how many there are of which they are some.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OptionPage {
    pub options: Vec<ChoiceOption>,
    pub total: usize,
    pub per_page: usize,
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

/// What becomes of the options a choice has once it takes an import, either way it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ImportOutcome {
    pub replace: Replaced,
    pub add: Added,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Replaced {
    /// How many of the options the choice has are in the import, and so stay.
    pub kept: usize,
    pub added: usize,
    pub removed: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Added {
    pub added: usize,
    /// How many options of the import the choice has already.
    pub skipped: usize,
}

/// What the page that names an option set tells of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub count: i64,
    /// The labels of its first options.
    pub first: Vec<String>,
}

/// An option that changed from one list to another, in a way, with how many did in all.
#[derive(db::FromRow)]
struct Told {
    change: String,
    label: String,
    before: Option<String>,
    after: Option<String>,
    total: i64,
    position: i32,
}

/// An option a choice lists itself, with its place, as the database compares it to others.
#[derive(Serialize)]
struct Listed<'a> {
    id: &'a str,
    label: &'a str,
    value: Option<&'a str>,
    position: usize,
}

/// An option of a set, with the set it is one of.
#[derive(db::FromRow)]
struct Held {
    option_set_id: Uuid,
    id: OptionId,
    label: String,
}

/// An option of a set as it is from then on, for the row that keeps it.
struct ChangedOption<'a> {
    id: &'a str,
    label: &'a str,
    value: Option<&'a str>,
    search: String,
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

    /// How many options whoever looks for one, or goes through them all, is told at once.
    pub const PAGE: usize = 20;

    /// How many of the options that changed the same way are told one by one.
    pub const CHANGES_SHOWN: usize = 5;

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

        let options: Vec<ChoiceOption> = options.iter().map(ImportedOption::to_option).collect();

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

    /// The options a choice has, wherever they are kept.
    pub async fn options_of(options: &ChoiceOptions) -> laravel::Result<Vec<ChoiceOption>> {
        match options {
            ChoiceOptions::Inline { items } => Ok(items.clone()),
            ChoiceOptions::OptionSet { option_set_id } => {
                OptionSet::find_or_fail(*option_set_id).await?.options().await
            }
        }
    }

    /// What changed from the options a choice had to those it has, wherever they are kept: as
    /// two schemas tell it of the options they list, with the first options only of those that
    /// were added, renamed, given another value or removed, and how many others were. The
    /// database compares them, so that no list is read whole.
    pub async fn changes(before: &ChoiceOptions, after: &ChoiceOptions) -> laravel::Result<Vec<PropertyChange>> {
        let (was_set, was_listed) = compared(before)?;
        let (set, listed) = compared(after)?;
        let shown = Self::CHANGES_SHOWN as i64;

        let mut told: Vec<Told> = db::query!(
            "WITH formerly AS ( \
                 SELECT id, label, value, position FROM option_set_options WHERE option_set_id = {was_set} \
                 UNION ALL \
                 SELECT id, label, value, position \
                 FROM jsonb_to_recordset({was_listed}::text::jsonb) AS listed(id text, label text, value text, position int) \
             ), currently AS ( \
                 SELECT id, label, value, position FROM option_set_options WHERE option_set_id = {set} \
                 UNION ALL \
                 SELECT id, label, value, position \
                 FROM jsonb_to_recordset({listed}::text::jsonb) AS listed(id text, label text, value text, position int) \
             ), kept AS ( \
                 SELECT formerly.label AS was_label, formerly.value AS was_value, formerly.position AS was_position, \
                        currently.label, currently.value, currently.position \
                 FROM formerly JOIN currently USING (id) \
             ) \
             (SELECT 'added' AS change, label, NULL::text AS before, NULL::text AS after, count(*) OVER () AS total, position \
              FROM currently WHERE NOT EXISTS (SELECT 1 FROM formerly WHERE formerly.id = currently.id) \
              ORDER BY position LIMIT {shown}) \
             UNION ALL \
             (SELECT 'renamed', label, was_label, label, count(*) OVER (), position \
              FROM kept WHERE was_label <> label ORDER BY position LIMIT {shown}) \
             UNION ALL \
             (SELECT 'revalued', label, was_value, value, count(*) OVER (), position \
              FROM kept WHERE was_value IS DISTINCT FROM value ORDER BY position LIMIT {shown}) \
             UNION ALL \
             (SELECT 'removed', label, NULL, NULL, count(*) OVER (), position \
              FROM formerly WHERE NOT EXISTS (SELECT 1 FROM currently WHERE currently.id = formerly.id) \
              ORDER BY position LIMIT {shown}) \
             UNION ALL \
             (SELECT 'reordered', '', NULL, NULL, 1, 0 WHERE EXISTS ( \
                  SELECT 1 FROM ( \
                      SELECT row_number() OVER (ORDER BY was_position) AS was_rank, \
                             row_number() OVER (ORDER BY position) AS rank \
                      FROM kept \
                  ) ranked WHERE was_rank <> rank))"
        )
        .select_as()
        .await?;

        told.sort_by_key(|told| told.position);

        let mut changes = Vec::new();

        for (name, change) in [
            ("added", OptionChange::Added),
            ("renamed", OptionChange::Renamed),
            ("revalued", OptionChange::Revalued),
            ("removed", OptionChange::Removed),
        ] {
            let told: Vec<&Told> = told.iter().filter(|told| told.change == name).collect();
            let others = told.first().map_or(0, |first| first.total as usize) - told.len();

            changes.extend(told.into_iter().map(|told| told.as_change(change)));

            if others > 0 {
                changes.push(PropertyChange::OtherOptions { change, count: others });
            }
        }

        if told.iter().any(|told| told.change == "reordered") {
            changes.push(PropertyChange::OptionsReordered);
        }

        Ok(changes)
    }

    /// A page of the options of a choice whose label has the text, for whoever looks for one or
    /// goes through them all: those whose label starts with the text come first, and both kinds in
    /// their order. Pages are counted from 1.
    pub async fn page(options: &ChoiceOptions, text: &str, page: usize) -> laravel::Result<OptionPage> {
        let per_page = Self::PAGE;
        let skipped = page.saturating_sub(1) * per_page;
        let key = search_key(text.trim());

        let (options, total) = match options {
            ChoiceOptions::Inline { items } => {
                let keyed = || items.iter().map(|item| (search_key(&item.label), item));
                let starting = keyed().filter(|(label, _)| label.starts_with(&key));
                let further = keyed().filter(|(label, _)| !label.starts_with(&key) && label.contains(&key));
                let found: Vec<&ChoiceOption> = starting.chain(further).map(|(_, item)| item).collect();
                let shown = found.iter().skip(skipped).take(per_page);

                (shown.map(|item| (*item).clone()).collect(), found.len())
            }
            ChoiceOptions::OptionSet { option_set_id } => {
                let starts = format!("{}%", like(&key));
                let has = format!("%{starts}");
                let limit = per_page as i64;
                let offset = skipped as i64;
                let total: i64 = db::query!(
                    "SELECT count(*) FROM option_set_options WHERE option_set_id = {option_set_id} AND search LIKE {has}"
                )
                .scalar()
                .await?
                .unwrap_or(0);
                let options = db::query!(
                    "SELECT id, label, value FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND search LIKE {has} \
                     ORDER BY search NOT LIKE {starts}, position LIMIT {limit} OFFSET {offset}"
                )
                .select_as()
                .await?;

                (options, total as usize)
            }
        };

        Ok(OptionPage {
            options,
            total,
            per_page,
        })
    }

    /// Those of the options of a choice that have the ids, in their order, to tell what they are.
    pub async fn among(options: &ChoiceOptions, ids: &[OptionId]) -> laravel::Result<Vec<ChoiceOption>> {
        match options {
            _ if ids.is_empty() => Ok(Vec::new()),
            ChoiceOptions::Inline { items } => {
                Ok(items.iter().filter(|item| ids.contains(&item.id)).cloned().collect())
            }
            ChoiceOptions::OptionSet { option_set_id } => {
                let ids: Vec<&str> = ids.iter().map(OptionId::as_str).collect();

                db::query!(
                    "SELECT id, label, value FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND id IN ({...ids}) ORDER BY position"
                )
                .select_as()
                .await
            }
        }
    }

    /// How many options each of the sets has, and what the first of them are.
    pub async fn summaries(sets: HashSet<Uuid>) -> laravel::Result<HashMap<Uuid, Summary>> {
        let mut summaries: HashMap<Uuid, Summary> = HashMap::new();

        if sets.is_empty() {
            return Ok(summaries);
        }

        let sets: Vec<Uuid> = sets.into_iter().collect();
        let shown = Summary::SHOWN;
        let counts: Vec<(Uuid, i64)> = db::query!(
            "SELECT option_set_id, count(*) FROM option_set_options \
             WHERE option_set_id IN ({...sets}) GROUP BY option_set_id"
        )
        .select_as()
        .await?;
        // The places of the options have gaps once some were removed.
        let first: Vec<(Uuid, String)> = db::query!(
            "SELECT option_sets.id, first.label FROM option_sets \
             CROSS JOIN LATERAL ( \
                 SELECT label, position FROM option_set_options \
                 WHERE option_set_id = option_sets.id ORDER BY position LIMIT {shown} \
             ) first \
             WHERE option_sets.id IN ({...sets}) ORDER BY option_sets.id, first.position"
        )
        .select_as()
        .await?;

        for (set, count) in counts {
            summaries.entry(set).or_default().count = count;
        }

        for (set, label) in first {
            summaries.entry(set).or_default().first.push(label);
        }

        Ok(summaries)
    }

    /// The labels of those of the options that their sets have, by set and by id.
    pub async fn labels(options: &HashSet<SetOption>) -> laravel::Result<HashMap<Uuid, HashMap<OptionId, String>>> {
        let mut labels: HashMap<Uuid, HashMap<OptionId, String>> = HashMap::new();

        if options.is_empty() {
            return Ok(labels);
        }

        let sets: HashSet<Uuid> = options.iter().map(|(set, _)| *set).collect();
        let sets: Vec<Uuid> = sets.into_iter().collect();
        let ids: HashSet<&str> = options.iter().map(|(_, id)| id.as_str()).collect();
        let ids: Vec<&str> = ids.into_iter().collect();

        // An id may be that of an option of another of the sets, which wasn't asked for.
        let held: Vec<Held> = db::query!(
            "SELECT option_set_id, id, label FROM option_set_options \
             WHERE option_set_id IN ({...sets}) AND id IN ({...ids})"
        )
        .select_as()
        .await?;

        for Held {
            option_set_id,
            id,
            label,
        } in held
        {
            if options.contains(&(option_set_id, id.clone())) {
                labels.entry(option_set_id).or_default().insert(id, label);
            }
        }

        Ok(labels)
    }

    /// Those of the options that their sets don't have.
    pub(super) async fn missing(options: HashSet<SetOption>) -> laravel::Result<HashSet<SetOption>> {
        let labels = Self::labels(&options).await?;
        let is_held = |(set, id): &SetOption| labels.get(set).is_some_and(|labels| labels.contains_key(id));

        Ok(options.into_iter().filter(|option| !is_held(option)).collect())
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
    /// from the schema. A set that was published is left as it is: a copy takes them, when
    /// there are any.
    async fn extend(
        self,
        schema: &mut Schema,
        had: &[ChoiceOption],
        imported: Vec<ChoiceOption>,
    ) -> laravel::Result<ChoiceOptions> {
        let mut added = added(had, imported);

        if added.is_empty() {
            return Ok(ChoiceOptions::OptionSet { option_set_id: self.id });
        }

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

    /// Gives some of the options another label or another value, and removes others. A set that
    /// was published is left as it is: a copy is changed, which the choice names from then on,
    /// when there is anything to change.
    pub(super) async fn edit(self, edits: SetEdits) -> laravel::Result<ChoiceOptions> {
        let SetEdits {
            mut changed,
            mut removed,
        } = edits;

        changed.retain(|option| !removed.contains(&option.id));
        changed.iter_mut().for_each(ChoiceOption::trim);

        // What changes nothing is left out: an option the set doesn't have, or one that is as it
        // was. A set none of it changes is not copied.
        let held = self
            .held(changed.iter().map(|option| &option.id).chain(&removed))
            .await?;

        changed.retain(|option| held.iter().any(|held| held.id == option.id && held != option));
        removed.retain(|id| held.iter().any(|held| held.id == *id));

        if changed.is_empty() && removed.is_empty() {
            return Ok(ChoiceOptions::OptionSet { option_set_id: self.id });
        }

        ChoiceOption::check_distinct(&changed)?;

        let changed: Vec<ChangedOption> = changed
            .iter()
            .map(|option| ChangedOption {
                id: option.id.as_str(),
                label: &option.label,
                value: option.value.as_deref(),
                search: search_key(&option.label),
            })
            .collect();
        let removed: Vec<&str> = removed.iter().map(OptionId::as_str).collect();

        self.check_unlike_kept(&changed, &removed).await?;

        let set = match self.published_at {
            Some(_) => self.fork().await?,
            None => self,
        };

        if !removed.is_empty() {
            db::query!("DELETE FROM option_set_options WHERE option_set_id = {set.id} AND id IN ({...removed})")
                .delete()
                .await?;
        }

        if !changed.is_empty() {
            let ids: Vec<&str> = changed.iter().map(|option| option.id).collect();

            // Two options may take the label or the value of each other, which the table refuses
            // of one row at a time: they first let go of those they have.
            db::query!(
                "UPDATE option_set_options SET label = chr(1) || id, value = NULL \
                 WHERE option_set_id = {set.id} AND id IN ({...ids})"
            )
            .update()
            .await?;
            db::query!(
                "UPDATE option_set_options AS options \
                 SET label = changed.label, value = changed.value, search = changed.search \
                 FROM (VALUES {...changed(id, label, value, search)}) AS changed (id, label, value, search) \
                 WHERE options.option_set_id = {set.id} AND options.id = changed.id"
            )
            .update()
            .await?;
        }

        let left = db::query!("SELECT EXISTS (SELECT 1 FROM option_set_options WHERE option_set_id = {set.id})")
            .scalar::<bool>()
            .await?;

        if left != Some(true) {
            return Err(SchemaError::NoOptions.into());
        }

        Ok(ChoiceOptions::OptionSet { option_set_id: set.id })
    }

    /// Those of the options of the ids that the set has, as it has them.
    async fn held(&self, ids: impl Iterator<Item = &OptionId>) -> laravel::Result<Vec<ChoiceOption>> {
        let ids: Vec<&str> = ids.map(OptionId::as_str).collect();

        if ids.is_empty() {
            return Ok(Vec::new());
        }

        db::query!(
            "SELECT id, label, value FROM option_set_options WHERE option_set_id = {self.id} AND id IN ({...ids})"
        )
        .select_as()
        .await
    }

    /// Checks that the options that change, which are told apart, are given neither the label
    /// nor the value of one the set keeps as it is.
    async fn check_unlike_kept(&self, changed: &[ChangedOption<'_>], removed: &[&str]) -> laravel::Result<()> {
        if changed.is_empty() {
            return Ok(());
        }

        let labels: Vec<&str> = changed.iter().map(|option| option.label).collect();
        let values: Vec<&str> = changed.iter().filter_map(|option| option.value).collect();

        let leaving: Vec<&str> = changed
            .iter()
            .map(|option| option.id)
            .chain(removed.iter().copied())
            .collect();

        let label: Option<String> = db::query!(
            "SELECT label FROM option_set_options \
             WHERE option_set_id = {self.id} AND label IN ({...labels}) AND id NOT IN ({...leaving}) LIMIT 1"
        )
        .scalar()
        .await?;

        if let Some(label) = label {
            return Err(SchemaError::DuplicateOptionLabel(label).into());
        }

        if values.is_empty() {
            return Ok(());
        }

        let value: Option<String> = db::query!(
            "SELECT value FROM option_set_options \
             WHERE option_set_id = {self.id} AND value IN ({...values}) AND id NOT IN ({...leaving}) LIMIT 1"
        )
        .scalar()
        .await?;

        match value {
            Some(value) => Err(SchemaError::DuplicateOptionValue(value).into()),
            None => Ok(()),
        }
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

impl FormOptions {
    /// The options the choice goes by from then on, given what its form says of them. `choice` is
    /// the node, unless it is new. An import adds to the options the form lists, or takes their
    /// place, rather than to those the choice was saved with, once they are checked. A choice
    /// whose options an option set keeps has them changed there, and goes on with the set when
    /// its form tells of no options. Any other lists those of its form.
    pub(super) async fn settle(
        self,
        repository: &Repository,
        schema: &mut Schema,
        published: Option<&Schema>,
        choice: Option<&NodeId>,
    ) -> laravel::Result<ChoiceOptions> {
        let saved = choice.and_then(|id| schema.options_of(id, published)).cloned();

        if let Some(import) = self.import {
            let current = match (saved, self.listed) {
                (Some(ChoiceOptions::OptionSet { .. }), Some(_)) => return Err(SchemaError::OptionsInSet.into()),
                (saved, None) => saved,
                (_, Some(items)) => Some(ChoiceOptions::Inline {
                    items: schema.listed(choice, published, items)?,
                }),
            };

            return import.take(repository, schema, current).await;
        }

        match (saved, self.listed) {
            (Some(ChoiceOptions::OptionSet { option_set_id }), _) if !self.edits.is_empty() => {
                OptionSet::find_or_fail(option_set_id).await?.edit(self.edits).await
            }
            _ if !self.edits.is_empty() => Err(SchemaError::OptionsNotInSet.into()),
            (Some(set @ ChoiceOptions::OptionSet { .. }), None) => Ok(set),
            (_, listed) => Ok(ChoiceOptions::Inline {
                items: listed.unwrap_or_default(),
            }),
        }
    }
}

impl SetEdits {
    fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.removed.is_empty()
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
    let same = same(had, &imported);

    imported
        .into_iter()
        .zip(same)
        .map(|(option, same)| match same.map(|place| &had[place]) {
            None => option,
            Some(same) => ChoiceOption {
                id: same.id.clone(),
                label: option.label,
                value: if has_values { option.value } else { same.value.clone() },
            },
        })
        .collect()
}

/// For each option of an import, the place of the option a choice had that it stands for: the
/// one of the same value or, failing that, of the same label, when no other stands for it.
fn same(had: &[ChoiceOption], imported: &[ChoiceOption]) -> Vec<Option<usize>> {
    let places = || had.iter().enumerate();
    let by_value: HashMap<&str, usize> = places()
        .filter_map(|(place, option)| Some((option.value.as_deref()?, place)))
        .collect();
    let by_label: HashMap<&str, usize> = places().map(|(place, option)| (option.label.as_str(), place)).collect();

    let mut same: Vec<Option<usize>> = imported
        .iter()
        .map(|option| by_value.get(option.value.as_deref()?).copied())
        .collect();
    let mut taken: HashSet<usize> = same.iter().flatten().copied().collect();

    for (option, same) in imported.iter().zip(&mut same) {
        if same.is_none()
            && let Some(place) = by_label.get(option.label.as_str())
            && taken.insert(*place)
        {
            *same = Some(*place);
        }
    }

    same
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

/// The options of a choice as the database compares them to others: the set that keeps them, or
/// those the choice lists itself, written out.
fn compared(options: &ChoiceOptions) -> laravel::Result<(Option<Uuid>, String)> {
    let listed = |items: &[ChoiceOption]| {
        let listed: Vec<Listed> = (0..)
            .zip(items)
            .map(|(position, item)| Listed {
                id: item.id.as_str(),
                label: &item.label,
                value: item.value.as_deref(),
                position,
            })
            .collect();

        serde_json::to_string(&listed)
    };

    Ok(match options {
        ChoiceOptions::Inline { items } => (None, listed(items)?),
        ChoiceOptions::OptionSet { option_set_id } => (Some(*option_set_id), listed(&[])?),
    })
}

impl Told {
    fn as_change(&self, change: OptionChange) -> PropertyChange {
        let label = self.label.clone();

        match change {
            OptionChange::Added => PropertyChange::OptionAdded { label },
            OptionChange::Removed => PropertyChange::OptionRemoved { label },
            OptionChange::Renamed => PropertyChange::OptionLabel(Values {
                before: self.before.clone().unwrap_or_default(),
                after: label,
            }),
            OptionChange::Revalued => PropertyChange::OptionValue {
                label,
                before: self.before.clone(),
                after: self.after.clone(),
            },
        }
    }
}

impl Schema {
    /// What it takes to make this schema the other one, as `diff` tells it, with what changed
    /// of the options that option sets keep, which the schemas only name.
    pub async fn diff_with_option_sets(&self, after: &Schema) -> laravel::Result<SchemaDiff> {
        let mut options = OptionChanges::new();

        for (choice, had, has) in self.choices_compared(after) {
            options.insert(choice.clone(), OptionSet::changes(had, has).await?);
        }

        Ok(self.diff_with(after, &options))
    }
}

impl ImportOutcome {
    /// What taking the imported options would do to those a choice has.
    pub fn of(had: &[ChoiceOption], imported: &[ImportedOption]) -> ImportOutcome {
        let imported: Vec<ChoiceOption> = imported.iter().map(ImportedOption::to_option).collect();
        let count = imported.len();
        let kept = same(had, &imported).into_iter().flatten().count();
        let added = added(had, imported).len();

        ImportOutcome {
            replace: Replaced {
                kept,
                added: count - kept,
                removed: had.len() - kept,
            },
            add: Added {
                added,
                skipped: count - added,
            },
        }
    }
}

impl ImportedOption {
    /// The option before a schema gives it an id.
    fn to_option(&self) -> ChoiceOption {
        ChoiceOption {
            id: OptionId::default(),
            label: self.label.clone(),
            value: self.value.clone(),
        }
    }
}

impl Summary {
    /// How many of the first options of a set are told.
    const SHOWN: i64 = 3;
}

/// The text as a pattern that only matches itself.
fn like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// The label as it is searched: without accents or capitals.
fn search_key(label: &str) -> String {
    label.ascii().to_lowercase()
}
