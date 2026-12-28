mod reader;
mod sheet;

use std::collections::{BTreeSet, HashMap, HashSet};

use laravel::db::{self, Condition};
use laravel::errors::Status;
use laravel::lang;
use laravel::model::{BelongsTo, create, model, update};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::models::schema::SchemaError;
use crate::models::schema::condition::SetOption;
use crate::models::schema::{
    CellError, Cells, ChoiceOption, ChoiceOptions, Fill, FillingOption, NodeId, NodeKind, OptionChange, OptionChanges,
    OptionId, PropertyChange, RefusedCell, SchemaDiff, SetVersion, Values, filled_in_both,
};
use crate::models::{Repository, Schema};

pub use reader::{ColumnTypes, Columns, LineProblem, READERS, ReadError, Table, listed, read_apart};

/// The options of a choice that has more of them than its schema lists, which only names the
/// set, and the version of its options the choice goes by. A set starts as an import, which a
/// choice takes within a day or never. Its options are then changed in place for as long as only
/// the draft names their version, and left as they are once a revision that names it is
/// published: what changes them from then on is written to another version, which has the options
/// that are as they were from the one before, and rows of its own for the others only.
#[model]
pub struct OptionSet {
    pub id: Uuid,
    pub repository_id: Uuid,
    /// When a choice took the set. An import no choice took yet has none.
    pub taken_at: Option<Timestamp>,
    /// The version of its options that changes are written to, which is the one the draft names.
    pub version: i32,
    /// The last version a revision was published with, if any was: 0 otherwise.
    pub published_version: i32,
    /// The fields an import fills in. The schema of the choice that took the set tells those the
    /// choice fills in.
    pub fills: Fills,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub repository: BelongsTo<Repository>,
}

/// The fields an import fills in, each from one of its columns.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, db::Json)]
#[serde(transparent)]
pub struct Fills(Vec<Fill>);

/// An option as an import brings it: what applicants read, what the option is known by outside
/// the form, if anything, and what it fills in other fields with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedOption {
    pub label: String,
    pub value: Option<String>,
    pub cells: Cells,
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
/// it takes them from, if it takes one, what it changes of those an option set keeps, and the
/// fields that they fill in, for those it lists, or no longer do, for those of a set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormOptions {
    pub listed: Option<Vec<FillingOption>>,
    pub filled: Vec<NodeId>,
    pub import: Option<Import>,
    pub edits: SetEdits,
    pub unfilled: Vec<NodeId>,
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
    #[error("{}", lang::get!("An import needs at least one option."))]
    #[status(422)]
    NoOptions,
    #[error("{}", lang::get!("A choice can have :max options.", max = OptionSet::MAX_OPTIONS))]
    #[status(422)]
    TooManyOptions,
    #[error("{}", lang::get!("The imported list is no longer there. Import it again."))]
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
    position: i64,
}

/// An option a choice lists itself, with its place, as the database compares it to others.
#[derive(Serialize)]
struct Listed<'a> {
    id: &'a str,
    label: &'a str,
    value: Option<&'a str>,
    cells: &'a Cells,
    position: usize,
}

/// An option of a set, as far as it is named.
#[derive(db::FromRow)]
struct Held {
    id: OptionId,
    label: String,
}

/// An option of a set with its place among the others.
#[derive(db::FromRow)]
struct Placed {
    id: OptionId,
    label: String,
    value: Option<String>,
    cells: Cells,
    position: i64,
}

/// What is written of an option, for one that an import brings as for one that a choice has.
struct Written<'a> {
    id: Option<&'a str>,
    label: &'a str,
    value: Option<&'a str>,
    cells: &'a Cells,
}

impl<'a> From<&'a FillingOption> for Written<'a> {
    fn from(FillingOption { option, cells }: &'a FillingOption) -> Self {
        Written {
            id: Some(option.id.as_str()).filter(|id| !id.is_empty()),
            label: &option.label,
            value: option.value.as_deref(),
            cells,
        }
    }
}

/// Before a schema gives the option an id.
impl<'a> From<&'a ImportedOption> for Written<'a> {
    fn from(option: &'a ImportedOption) -> Self {
        Written {
            id: None,
            label: &option.label,
            value: option.value.as_deref(),
            cells: &option.cells,
        }
    }
}

/// A row of `option_set_options` to add.
struct NewOption<'a> {
    option_set_id: Uuid,
    position: i64,
    id: Option<&'a str>,
    label: &'a str,
    value: Option<&'a str>,
    search: String,
    cells: &'a Cells,
    from_version: i32,
}

/// One of the first options of a set, as `OptionSet::listed` reads them.
#[derive(db::FromRow)]
struct FirstOption {
    option_set_id: Uuid,
    version: i32,
    id: OptionId,
    label: String,
    value: Option<String>,
}

/// A version of a set, for the query that is told of several.
struct Named {
    option_set_id: Uuid,
    version: i32,
}

/// What it takes to have the options of a set become others: the ones that go or change, and
/// the ones that come in their place or are new, each with its place.
struct Rewrite<'a> {
    retired: Vec<&'a str>,
    added: Vec<(i64, &'a FillingOption)>,
}

impl OptionSet {
    pub const MAX_OPTIONS: usize = 50_000;

    /// How long an import waits for a choice to take it.
    const IMPORT_HOURS: i64 = 24;

    /// How many options whoever looks for one, or goes through them all, is told at once.
    pub const PAGE: usize = 20;

    /// How many of the options that changed the same way are told one by one.
    pub const CHANGES_SHOWN: usize = 5;

    /// How many options are added at once: each takes eight of the parameters a query can have.
    const BATCH: usize = 8_000;

    /// How far apart the options of a set are placed, for others to come between them later
    /// without any of them moving.
    const ROOM: i64 = 1 << 20;

    /// Keeps the options for a choice of the repository's form to take, with the fields that
    /// picking one fills in. They are told apart by their labels, and by their values for those
    /// that have one.
    pub async fn import(
        repository: &Repository,
        options: &[ImportedOption],
        fills: Vec<Fill>,
    ) -> laravel::Result<OptionSet> {
        if options.is_empty() {
            return Err(ImportError::NoOptions.into());
        }

        if options.len() > Self::MAX_OPTIONS {
            return Err(ImportError::TooManyOptions.into());
        }

        let fills = Fills(fills);

        db::transaction(async |_| {
            let set = create!(OptionSet {
                repository_id: repository.id,
                version: 1,
                published_version: 0,
                fills,
            })
            .await?;

            set.add(spaced(options)).await?;

            Ok(set)
        })
        .await
    }

    /// Gives the repository a set of its own with the options of the version, for the form it takes
    /// from another. They keep their ids, and what they fill in other fields with.
    pub(super) async fn copy(set: SetVersion, repository: &Repository) -> laravel::Result<SetVersion> {
        let SetVersion { option_set_id, version } = set;
        let taken_at: Timestamp = laravel::now().into();
        let copy = create!(OptionSet {
            repository_id: repository.id,
            taken_at,
            version: 1,
            published_version: 0,
            fills: Fills::default(),
        })
        .await?;

        db::query!(
            "INSERT INTO option_set_options (option_set_id, position, id, label, value, search, cells, from_version) \
             SELECT {copy.id}::uuid, position, id, label, value, search, cells, {copy.version}::integer \
             FROM option_set_options \
             WHERE option_set_id = {option_set_id} \
               AND from_version <= {version} AND (until_version IS NULL OR until_version > {version})"
        )
        .insert()
        .await?;

        Ok(copy.named())
    }

    /// The imports no choice took in time, which none will.
    pub fn is_abandoned() -> Condition {
        let imported_before = laravel::now().minus(Self::IMPORT_HOURS.hours()).timestamp();

        OptionSet::taken_at.is_null() & OptionSet::created_at.lt(imported_before)
    }

    /// The set at the version that is written to, as a choice names it.
    pub fn named(&self) -> SetVersion {
        SetVersion {
            option_set_id: self.id,
            version: self.version,
        }
    }

    /// The options of the set as they are now, in order. Those of an import have no id yet.
    pub async fn options(&self) -> laravel::Result<Vec<ChoiceOption>> {
        db::query!(
            "SELECT coalesce(id, '') AS id, label, value FROM option_set_options \
             WHERE option_set_id = {self.id} AND until_version IS NULL ORDER BY position"
        )
        .select_as()
        .await
    }

    /// The options a choice has, wherever they are kept.
    pub async fn options_of(options: &ChoiceOptions) -> laravel::Result<Vec<ChoiceOption>> {
        match options {
            ChoiceOptions::Inline { items, .. } => Ok(items.iter().map(|item| item.option.clone()).collect()),
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                db::query!(
                    "SELECT id, label, value FROM option_set_options \
                     WHERE option_set_id = {option_set_id} \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version}) \
                     ORDER BY position"
                )
                .select_as()
                .await
            }
        }
    }

    /// What picking the option of a choice fills in the fields with that the choice fills in, of
    /// those it has anything for.
    pub async fn cells_of(options: &ChoiceOptions, option: &OptionId) -> laravel::Result<Cells> {
        let mut cells = OptionSet::cells_of_each(options, &[option]).await?;

        Ok(cells.remove(option).unwrap_or_default())
    }

    /// As `cells_of`, for several options of the choice at once, by their ids.
    pub async fn cells_of_each(
        options: &ChoiceOptions,
        picked: &[&OptionId],
    ) -> laravel::Result<HashMap<OptionId, Cells>> {
        let found: Vec<(OptionId, Cells)> = match options {
            _ if picked.is_empty() => Vec::new(),
            ChoiceOptions::Inline { items, .. } => items
                .iter()
                .filter(|item| picked.contains(&&item.option.id))
                .map(|item| (item.option.id.clone(), item.cells.clone()))
                .collect(),
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                let ids: Vec<&str> = picked.iter().map(|option| option.as_str()).collect();

                db::query!(
                    "SELECT id, cells FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND id IN ({...ids}) \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version})"
                )
                .select_as()
                .await?
            }
        };

        Ok(found
            .into_iter()
            .map(|(id, mut cells)| {
                // A field that the choice no longer fills in leaves its cells behind in a set.
                cells.retain_for(options.fills());

                (id, cells)
            })
            .collect())
    }

    /// What changed from the options a choice had to those it has, wherever they are kept: as
    /// two schemas tell it of the options they list, with the first options only of those that
    /// were added, renamed, given another value or removed, and how many others were. So are
    /// those that fill in a field the choice filled in already with something else. The database
    /// compares them, so that no list is read whole.
    pub async fn changes(before: &ChoiceOptions, after: &ChoiceOptions) -> laravel::Result<Vec<PropertyChange>> {
        let (was_set, was_version, was_listed) = compared(before)?;
        let (set, version, listed) = compared(after)?;
        // Two versions of a set have the rows of the options that are as they were in common:
        // only the others are compared.
        let is_same_set = set.is_some() && set == was_set;
        let shown = Self::CHANGES_SHOWN as i64;
        let filled: Vec<&NodeId> = filled_in_both(before, after).collect();
        let filled = serde_json::to_string(&filled)?;

        let mut told: Vec<Told> = db::query!(
            "WITH formerly AS ( \
                 SELECT id, label, value, cells, position FROM option_set_options \
                 WHERE option_set_id = {was_set} \
                   AND from_version <= {was_version} AND (until_version IS NULL OR until_version > {was_version}) \
                   AND NOT ({is_same_set} AND from_version <= {version} \
                            AND (until_version IS NULL OR until_version > {version})) \
                 UNION ALL \
                 SELECT id, label, value, cells, position \
                 FROM jsonb_to_recordset({was_listed}::text::jsonb) AS listed(id text, label text, value text, cells jsonb, position bigint) \
             ), currently AS ( \
                 SELECT id, label, value, cells, position FROM option_set_options \
                 WHERE option_set_id = {set} \
                   AND from_version <= {version} AND (until_version IS NULL OR until_version > {version}) \
                   AND NOT ({is_same_set} AND from_version <= {was_version} \
                            AND (until_version IS NULL OR until_version > {was_version})) \
                 UNION ALL \
                 SELECT id, label, value, cells, position \
                 FROM jsonb_to_recordset({listed}::text::jsonb) AS listed(id text, label text, value text, cells jsonb, position bigint) \
             ), kept AS ( \
                 SELECT formerly.label AS was_label, formerly.value AS was_value, formerly.position AS was_position, \
                        formerly.cells AS was_cells, \
                        currently.label, currently.value, currently.cells, currently.position \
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
             (SELECT 'refilled', label, NULL, NULL, count(*) OVER (), position \
              FROM kept WHERE EXISTS ( \
                  SELECT 1 FROM jsonb_array_elements_text({filled}::text::jsonb) AS field(id) \
                  WHERE was_cells ->> field.id IS DISTINCT FROM cells ->> field.id \
              ) ORDER BY position LIMIT {shown}) \
             UNION ALL \
             (SELECT 'removed', label, NULL, NULL, count(*) OVER (), position \
              FROM formerly WHERE NOT EXISTS (SELECT 1 FROM currently WHERE currently.id = formerly.id) \
              ORDER BY position LIMIT {shown}) \
             UNION ALL \
             (SELECT 'reordered', '', NULL, NULL, 1, 0::bigint WHERE EXISTS ( \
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
            ("refilled", OptionChange::Refilled),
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
            ChoiceOptions::Inline { items, .. } => {
                let keyed = || items.iter().map(|item| (search_key(&item.option.label), &item.option));
                let starting = keyed().filter(|(label, _)| label.starts_with(&key));
                let further = keyed().filter(|(label, _)| !label.starts_with(&key) && label.contains(&key));
                let found: Vec<&ChoiceOption> = starting.chain(further).map(|(_, item)| item).collect();
                let shown = found.iter().skip(skipped).take(per_page);

                (shown.map(|item| (*item).clone()).collect(), found.len())
            }
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                let starts = format!("{}%", like(&key));
                let has = format!("%{starts}");
                let limit = per_page as i64;
                let offset = skipped as i64;
                let total: i64 = db::query!(
                    "SELECT count(*) FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND search LIKE {has} \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version})"
                )
                .scalar()
                .await?
                .unwrap_or(0);
                let options = db::query!(
                    "SELECT id, label, value FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND search LIKE {has} \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version}) \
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
            ChoiceOptions::Inline { items, .. } => {
                let listed = items.iter().map(|item| &item.option);

                Ok(listed.filter(|option| ids.contains(&option.id)).cloned().collect())
            }
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                let ids: Vec<&str> = ids.iter().map(OptionId::as_str).collect();

                db::query!(
                    "SELECT id, label, value FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND id IN ({...ids}) \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version}) \
                     ORDER BY position"
                )
                .select_as()
                .await
            }
        }
    }

    /// Those of the options of a choice that are called by one of the names, in their order. A name
    /// is that of the option whose id it is, or else whose value, or else whose label.
    pub async fn named_any(options: &ChoiceOptions, names: &[String]) -> laravel::Result<Vec<ChoiceOption>> {
        let mut called: Vec<ChoiceOption> = match options {
            _ if names.is_empty() => Vec::new(),
            ChoiceOptions::Inline { items, .. } => items.iter().map(|item| item.option.clone()).collect(),
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                db::query!(
                    "SELECT id, label, value FROM option_set_options \
                     WHERE option_set_id = {option_set_id} \
                       AND (id IN ({...names}) OR value IN ({...names}) OR label IN ({...names})) \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version}) \
                     ORDER BY position"
                )
                .select_as()
                .await?
            }
        };
        let named: HashSet<OptionId> = names
            .iter()
            .filter_map(|name| {
                let by = |is: &dyn Fn(&ChoiceOption) -> bool| called.iter().find(|option| is(option));

                by(&|option| option.id.as_str() == name)
                    .or_else(|| by(&|option| option.value.as_ref() == Some(name)))
                    .or_else(|| by(&|option| option.label == *name))
                    .map(|option| option.id.clone())
            })
            .collect();
        called.retain(|option| named.contains(&option.id));

        Ok(called)
    }

    /// The option of a choice that a cell names: the one whose value it is, or else whose label.
    pub async fn named_by(options: &ChoiceOptions, cell: &str) -> laravel::Result<Option<ChoiceOption>> {
        let name = cell.trim();
        let called: Vec<ChoiceOption> = match options {
            ChoiceOptions::Inline { items, .. } => {
                let listed = items.iter().map(|item| &item.option);
                let is_called = |option: &&ChoiceOption| option.value.as_deref() == Some(name) || option.label == name;

                listed.filter(is_called).cloned().collect()
            }
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                db::query!(
                    "SELECT id, label, value FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND (value = {name} OR label = {name}) \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version}) \
                     ORDER BY position"
                )
                .select_as()
                .await?
            }
        };
        let by_value = called.iter().position(|option| option.value.as_deref() == Some(name));

        Ok(called.into_iter().nth(by_value.unwrap_or(0)))
    }

    /// Those of the options of a choice that go by one of the names, the way a cell names one: see
    /// `named_by`. In their order, for a choice that lists them.
    pub async fn named_among<'a>(
        options: &ChoiceOptions,
        names: impl IntoIterator<Item = &'a str>,
    ) -> laravel::Result<Vec<ChoiceOption>> {
        let names: HashSet<&str> = names.into_iter().map(str::trim).collect();

        match options {
            _ if names.is_empty() => Ok(Vec::new()),
            ChoiceOptions::Inline { items, .. } => {
                let listed = items.iter().map(|item| &item.option);
                let goes_by = |option: &&ChoiceOption| {
                    option.value.as_deref().is_some_and(|value| names.contains(value))
                        || names.contains(option.label.as_str())
                };

                Ok(listed.filter(goes_by).cloned().collect())
            }
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                let asked: Vec<&str> = names.into_iter().collect();
                let mut named = Vec::new();

                for asked in asked.chunks(Self::BATCH) {
                    let asked = asked.to_vec();
                    let found: Vec<ChoiceOption> = db::query!(
                        "SELECT id, label, value FROM option_set_options \
                         WHERE option_set_id = {option_set_id} AND (value IN ({...asked}) OR label IN ({...asked})) \
                           AND from_version <= {version} AND (until_version IS NULL OR until_version > {version}) \
                         ORDER BY position"
                    )
                    .select_as()
                    .await?;

                    named.extend(found);
                }

                Ok(named)
            }
        }
    }

    /// Those of the names that an option of the choice goes by: see `named_among`.
    pub async fn naming<'a>(
        options: &ChoiceOptions,
        names: impl IntoIterator<Item = &'a str>,
    ) -> laravel::Result<HashSet<String>> {
        let names: HashSet<&str> = names.into_iter().map(str::trim).collect();
        let named = Self::named_among(options, names.iter().copied()).await?;
        let goes_by = named.into_iter().flat_map(|option| [Some(option.label), option.value]);

        Ok(goes_by.flatten().filter(|name| names.contains(name.as_str())).collect())
    }

    /// What the options of a choice have for a field, each cell once.
    pub async fn cells_for(options: &ChoiceOptions, field: &NodeId) -> laravel::Result<Vec<String>> {
        match options {
            ChoiceOptions::Inline { items, .. } => {
                let cells: BTreeSet<&str> = items.iter().filter_map(|item| item.cells.get(field)).collect();

                Ok(cells.into_iter().map(str::to_owned).collect())
            }
            ChoiceOptions::OptionSet {
                option_set_id, version, ..
            } => {
                let field = field.as_str();
                let cells: Vec<(String,)> = db::query!(
                    "SELECT DISTINCT cells ->> {field} FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND cells ->> {field} IS NOT NULL \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version})"
                )
                .select_as()
                .await?;

                Ok(cells.into_iter().map(|(cell,)| cell).collect())
            }
        }
    }

    /// How many options each of the sets has at the version it is named at, and what the first of
    /// them are.
    pub async fn summaries(sets: HashSet<SetVersion>) -> laravel::Result<HashMap<SetVersion, Summary>> {
        let mut summaries: HashMap<SetVersion, Summary> = HashMap::new();

        if sets.is_empty() {
            return Ok(summaries);
        }

        let named: Vec<Named> = sets.into_iter().map(Named::from).collect();
        let shown = Summary::SHOWN;
        let counts: Vec<(Uuid, i32, i64)> = db::query!(
            "SELECT named.option_set_id, named.version, count(*) \
             FROM (VALUES {...named(option_set_id, version)}) AS named (option_set_id, version) \
             JOIN option_set_options AS options ON options.option_set_id = named.option_set_id \
              AND options.from_version <= named.version \
              AND (options.until_version IS NULL OR options.until_version > named.version) \
             GROUP BY named.option_set_id, named.version"
        )
        .select_as()
        .await?;
        let first: Vec<(Uuid, i32, String)> = db::query!(
            "SELECT named.option_set_id, named.version, first.label \
             FROM (VALUES {...named(option_set_id, version)}) AS named (option_set_id, version) \
             CROSS JOIN LATERAL ( \
                 SELECT label, position FROM option_set_options AS options \
                 WHERE options.option_set_id = named.option_set_id \
                   AND options.from_version <= named.version \
                   AND (options.until_version IS NULL OR options.until_version > named.version) \
                 ORDER BY position LIMIT {shown} \
             ) first \
             ORDER BY named.option_set_id, named.version, first.position"
        )
        .select_as()
        .await?;

        for (option_set_id, version, count) in counts {
            summaries
                .entry(SetVersion { option_set_id, version })
                .or_default()
                .count = count;
        }

        for (option_set_id, version, label) in first {
            let summary = summaries.entry(SetVersion { option_set_id, version }).or_default();

            summary.first.push(label);
        }

        Ok(summaries)
    }

    /// All the options of each of the sets that has at most so many at the version it is named
    /// at, in their order. A set that has more is left out, having only its first read.
    pub async fn listed(
        sets: HashSet<SetVersion>,
        at_most: usize,
    ) -> laravel::Result<HashMap<SetVersion, Vec<ChoiceOption>>> {
        let mut listed: HashMap<SetVersion, Vec<ChoiceOption>> = HashMap::new();

        if sets.is_empty() {
            return Ok(listed);
        }

        let named: Vec<Named> = sets.into_iter().map(Named::from).collect();
        let read = at_most as i64 + 1;
        let first: Vec<FirstOption> = db::query!(
            "SELECT named.option_set_id, named.version, first.id, first.label, first.value \
             FROM (VALUES {...named(option_set_id, version)}) AS named (option_set_id, version) \
             CROSS JOIN LATERAL ( \
                 SELECT id, label, value, position FROM option_set_options AS options \
                 WHERE options.option_set_id = named.option_set_id \
                   AND options.from_version <= named.version \
                   AND (options.until_version IS NULL OR options.until_version > named.version) \
                 ORDER BY position LIMIT {read} \
             ) first \
             ORDER BY named.option_set_id, named.version, first.position"
        )
        .select_as()
        .await?;

        for option in first {
            let set = SetVersion {
                option_set_id: option.option_set_id,
                version: option.version,
            };

            listed.entry(set).or_default().push(ChoiceOption {
                id: option.id,
                label: option.label,
                value: option.value,
            });
        }
        listed.retain(|_, options| options.len() <= at_most);

        Ok(listed)
    }

    /// The labels of those of the options that their sets have at the version they are named at,
    /// by set and by id.
    pub async fn labels(
        options: &HashSet<SetOption>,
    ) -> laravel::Result<HashMap<SetVersion, HashMap<OptionId, String>>> {
        let mut labels: HashMap<SetVersion, HashMap<OptionId, String>> = HashMap::new();
        let mut by_set: HashMap<SetVersion, Vec<&str>> = HashMap::new();

        for (set, id) in options {
            by_set.entry(*set).or_default().push(id.as_str());
        }

        // The conditions of a form may name more options than a query takes parameters.
        for (set, ids) in by_set {
            let SetVersion { option_set_id, version } = set;

            for ids in ids.chunks(Self::BATCH) {
                let held: Vec<Held> = db::query!(
                    "SELECT id, label FROM option_set_options \
                     WHERE option_set_id = {option_set_id} AND id IN ({...ids}) \
                       AND from_version <= {version} AND (until_version IS NULL OR until_version > {version})"
                )
                .select_as()
                .await?;

                if !held.is_empty() {
                    labels
                        .entry(set)
                        .or_default()
                        .extend(held.into_iter().map(|held| (held.id, held.label)));
                }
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

    /// Leaves the options of the sets as they are from now on: a revision that names them was
    /// published. What changes them next is written to another version.
    pub(super) async fn freeze(sets: HashSet<SetVersion>) -> laravel::Result<()> {
        if sets.is_empty() {
            return Ok(());
        }

        let sets: Vec<Uuid> = sets.into_iter().map(|set| set.option_set_id).collect();

        db::query!("UPDATE option_sets SET published_version = version WHERE id IN ({...sets})")
            .update()
            .await?;

        Ok(())
    }

    /// Takes back what only the draft had of the sets, which no longer names them: the version
    /// it wrote to, for a set a revision was published with, and the whole set for any other.
    pub(super) async fn leave(sets: Vec<Uuid>) -> laravel::Result<()> {
        if sets.is_empty() {
            return Ok(());
        }

        OptionSet::query()
            .filter(OptionSet::id.is_in(sets.clone()) & OptionSet::published_version.eq(0))
            .delete()
            .await?;

        db::query!(
            "DELETE FROM option_set_options AS options USING option_sets AS sets \
             WHERE sets.id = options.option_set_id AND sets.id IN ({...sets}) \
               AND options.from_version > sets.published_version"
        )
        .delete()
        .await?;
        db::query!(
            "UPDATE option_set_options AS options SET until_version = NULL FROM option_sets AS sets \
             WHERE sets.id = options.option_set_id AND sets.id IN ({...sets}) \
               AND options.until_version > sets.published_version"
        )
        .update()
        .await?;
        db::query!("UPDATE option_sets SET version = published_version WHERE id IN ({...sets})")
            .update()
            .await?;

        Ok(())
    }

    /// Has the set keep the options and nothing else, as those of a choice, which names it from
    /// now on.
    async fn hold(mut self, options: &[FillingOption]) -> laravel::Result<SetVersion> {
        db::query!("DELETE FROM option_set_options WHERE option_set_id = {self.id}")
            .delete()
            .await?;

        self.add(spaced(options)).await?;

        if self.taken_at.is_none() {
            let taken_at: Timestamp = laravel::now().into();

            update!(self { taken_at }).await?;
        }

        Ok(self.named())
    }

    /// Has changes written to a version of their own, for a set whose last one was published.
    async fn advance(&mut self) -> laravel::Result<()> {
        if self.version == self.published_version {
            let version = self.version + 1;

            update!(self { version }).await?;
        }

        Ok(())
    }

    /// Adds the options to the version that is written to, each at its place.
    async fn add<'a>(&self, options: impl IntoIterator<Item = (i64, impl Into<Written<'a>>)>) -> laravel::Result<()> {
        let rows: Vec<NewOption> = options
            .into_iter()
            .map(|(position, option)| {
                let Written {
                    id,
                    label,
                    value,
                    cells,
                } = option.into();

                NewOption {
                    option_set_id: self.id,
                    position,
                    id,
                    label,
                    value,
                    search: search_key(label),
                    cells,
                    from_version: self.version,
                }
            })
            .collect();

        for batch in rows.chunks(Self::BATCH) {
            db::query!(
                "INSERT INTO option_set_options (option_set_id, position, id, label, value, search, cells, from_version) \
                 VALUES {...batch(option_set_id, position, id, label, value, search, cells, from_version)}"
            )
            .insert()
            .await?;
        }

        Ok(())
    }

    /// Takes the options out of the version that is written to. The rows it wrote itself go, and
    /// those it had from the versions before are left to them.
    async fn retire(&self, ids: &[&str]) -> laravel::Result<()> {
        for ids in ids.chunks(Self::BATCH) {
            db::query!(
                "DELETE FROM option_set_options \
                 WHERE option_set_id = {self.id} AND from_version = {self.version} AND id IN ({...ids})"
            )
            .delete()
            .await?;
            // Told the way the options of a version are, which has the rows looked up by their ids
            // rather than gone through.
            db::query!(
                "UPDATE option_set_options SET until_version = {self.version} \
                 WHERE option_set_id = {self.id} AND id IN ({...ids}) \
                   AND from_version < {self.version} AND (until_version IS NULL OR until_version > {self.version})"
            )
            .update()
            .await?;
        }

        Ok(())
    }

    /// The options of the set as they are now, in order, each with its place. Those of an import
    /// have no id yet.
    async fn placed(&self) -> laravel::Result<Vec<Placed>> {
        db::query!(
            "SELECT coalesce(id, '') AS id, label, value, cells, position FROM option_set_options \
             WHERE option_set_id = {self.id} AND until_version IS NULL ORDER BY position"
        )
        .select_as()
        .await
    }

    /// Those of the options of the ids that the set has now, as it has them.
    async fn held(&self, ids: impl Iterator<Item = &OptionId>) -> laravel::Result<Vec<Placed>> {
        let ids: Vec<&str> = ids.map(OptionId::as_str).collect();

        if ids.is_empty() {
            return Ok(Vec::new());
        }

        db::query!(
            "SELECT id, label, value, cells, position FROM option_set_options \
             WHERE option_set_id = {self.id} AND id IN ({...ids}) \
               AND from_version <= {self.version} AND (until_version IS NULL OR until_version > {self.version})"
        )
        .select_as()
        .await
    }

    /// Adds to the set those of the imported options that it doesn't have, which get their ids
    /// from the schema and come after the others. `gained` are the fields the choice fills in from
    /// now on and didn't: the options it had, each at its place, lose what they were left with from
    /// when they last filled them in. Nothing changes of a set that has all the options, and
    /// nothing left behind.
    async fn extend(
        mut self,
        schema: &mut Schema,
        had: &[FillingOption],
        places: &[i64],
        gained: &[&NodeId],
        imported: Vec<FillingOption>,
    ) -> laravel::Result<SetVersion> {
        let mut added = added(had, imported);
        let cleared: Vec<(i64, FillingOption)> = places
            .iter()
            .zip(had)
            .filter(|(_, kept)| gained.iter().any(|field| kept.cells.get(field).is_some()))
            .map(|(place, kept)| {
                let kept = FillingOption {
                    option: kept.option.clone(),
                    cells: kept.cells.clone().without(gained),
                };

                (*place, kept)
            })
            .collect();

        if added.is_empty() && cleared.is_empty() {
            return Ok(self.named());
        }

        if had.len() + added.len() > Self::MAX_OPTIONS {
            return Err(ImportError::TooManyOptions.into());
        }

        schema.identify(added.iter_mut().map(|added| &mut added.option))?;

        let retired: Vec<&str> = cleared.iter().map(|(_, kept)| kept.option.id.as_str()).collect();
        let last = places.last().copied().unwrap_or(0);
        let added = (1..).map(|place| last + place * Self::ROOM).zip(&added);

        self.advance().await?;
        self.retire(&retired).await?;
        self.add(cleared.iter().map(|(place, kept)| (*place, kept)).chain(added))
            .await?;

        Ok(self.named())
    }

    /// Has the options of the set become others, as `Rewrite` tells it.
    async fn rewrite(mut self, rewrite: Rewrite<'_>) -> laravel::Result<SetVersion> {
        if rewrite.is_empty() {
            return Ok(self.named());
        }

        self.advance().await?;
        self.retire(&rewrite.retired).await?;
        self.add(rewrite.added).await?;

        Ok(self.named())
    }

    /// Gives some of the options another label or another value, and removes others. Nothing
    /// changes of a set that has them as they are told, or has none of them.
    async fn edit(mut self, edits: SetEdits) -> laravel::Result<SetVersion> {
        let SetEdits {
            mut changed,
            mut removed,
        } = edits;

        ChoiceOption::check_named_once(&changed)?;

        changed.retain(|option| !removed.contains(&option.id));
        changed.iter_mut().for_each(ChoiceOption::trim);

        let held = self
            .held(changed.iter().map(|option| &option.id).chain(&removed))
            .await?;
        let held: HashMap<&OptionId, &Placed> = held.iter().map(|held| (&held.id, held)).collect();

        changed.retain(|option| held.get(&option.id).is_some_and(|held| !held.is(option)));
        removed.retain(|id| held.contains_key(id));

        if changed.is_empty() && removed.is_empty() {
            return Ok(self.named());
        }

        ChoiceOption::check_distinct(&changed)?;
        self.check_unlike_kept(&changed, &removed).await?;

        let retired = changed.iter().map(|option| &option.id).chain(&removed);
        let retired: Vec<&str> = retired.map(OptionId::as_str).collect();
        let added: Vec<(i64, FillingOption)> = changed
            .iter()
            .map(|option| {
                let held = held[&option.id];
                let kept = FillingOption {
                    option: option.clone(),
                    cells: held.cells.clone(),
                };

                (held.position, kept)
            })
            .collect();

        self.advance().await?;
        self.retire(&retired).await?;
        self.add(added.iter().map(|(position, kept)| (*position, kept))).await?;

        let left = db::query!(
            "SELECT EXISTS (SELECT 1 FROM option_set_options WHERE option_set_id = {self.id} AND until_version IS NULL)"
        )
        .scalar::<bool>()
        .await?;

        if left != Some(true) {
            return Err(SchemaError::NoOptions.into());
        }

        Ok(self.named())
    }

    /// Checks that the options that change, which are told apart, are given neither the label
    /// nor the value of one the set keeps as it is.
    async fn check_unlike_kept(&self, changed: &[ChoiceOption], removed: &[OptionId]) -> laravel::Result<()> {
        if changed.is_empty() {
            return Ok(());
        }

        let labels: Vec<&str> = changed.iter().map(|option| option.label.as_str()).collect();
        let values: Vec<&str> = changed.iter().filter_map(|option| option.value.as_deref()).collect();
        let leaving = changed.iter().map(|option| &option.id).chain(removed);
        let leaving: Vec<&str> = leaving.map(OptionId::as_str).collect();

        let label: Option<String> = db::query!(
            "SELECT label FROM option_set_options \
             WHERE option_set_id = {self.id} AND until_version IS NULL \
               AND label IN ({...labels}) AND id NOT IN ({...leaving}) LIMIT 1"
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
             WHERE option_set_id = {self.id} AND until_version IS NULL \
               AND value IN ({...values}) AND id NOT IN ({...leaving}) LIMIT 1"
        )
        .scalar()
        .await?;

        match value {
            Some(value) => Err(SchemaError::DuplicateOptionValue(value).into()),
            None => Ok(()),
        }
    }
}

impl FormOptions {
    /// The options the choice goes by from then on, given what its form says of them. `choice` is
    /// the node, unless it is new. An import adds to the options the form lists, or takes their
    /// place, rather than to those the choice was saved with, once they are checked. A choice
    /// whose options an option set keeps has them changed there, and goes on with the set as it
    /// is when its form tells of no options, filling in the fields it did but for those it is told
    /// not to. Any other lists those of its form.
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
                (saved, Some(items)) => {
                    let fills = fills_listed(self.filled, saved.as_ref());
                    check_cells(schema, &items, &fills).await?;

                    Some(ChoiceOptions::listing(schema.listed(choice, published, items)?, fills))
                }
            };

            return import.take(repository, schema, current).await;
        }

        let is_edited = !self.edits.is_empty();

        match saved {
            Some(ChoiceOptions::OptionSet {
                option_set_id,
                version,
                mut fills,
            }) if is_edited || self.listed.is_none() => {
                let set = match is_edited {
                    true => OptionSet::find_or_fail(option_set_id).await?.edit(self.edits).await?,
                    false => SetVersion { option_set_id, version },
                };

                fills.retain(|fill| !self.unfilled.contains(&fill.node));

                Ok(set.filling(fills))
            }
            _ if is_edited => Err(SchemaError::OptionsNotInSet.into()),
            saved => {
                let items = self.listed.unwrap_or_default();
                let fills = fills_listed(self.filled, saved.as_ref());
                check_cells(schema, &items, &fills).await?;

                Ok(ChoiceOptions::listing(items, fills))
            }
        }
    }
}

/// The choices among the fields that are filled in, each with the options it has.
fn choices_filled<'a>(schema: &'a Schema, fills: &'a [Fill]) -> impl Iterator<Item = (&'a NodeId, &'a ChoiceOptions)> {
    fills
        .iter()
        .filter_map(|fill| match &schema.node(&fill.node)?.attributes.kind {
            NodeKind::Choice { options, .. } => Some((&fill.node, options)),
            _ => None,
        })
}

/// Checks that the fields can take what the options a form lists fill them in with: what a cell
/// has to be read as, and for a choice, an option that the cell names.
async fn check_cells(schema: &Schema, items: &[FillingOption], fills: &[Fill]) -> laravel::Result<()> {
    let mut refused = schema.refused_cells(items, fills);

    for (field, options) in choices_filled(schema, fills) {
        let cells = || {
            (0..)
                .zip(items)
                .filter_map(|(place, item)| Some((place, item.cells.get(field)?)))
        };
        let named = OptionSet::naming(options, cells().map(|(_, cell)| cell)).await?;
        let unnamed = cells().filter(|(_, cell)| !named.contains(cell.trim()));

        refused.extend(unnamed.map(|(place, _)| RefusedCell {
            option: place,
            field: field.clone(),
            error: CellError::NotAnOption,
        }));
    }

    match refused.is_empty() {
        true => Ok(()),
        false => Err(SchemaError::CellsRefused(refused).into()),
    }
}

/// Leaves out the cells for a choice that name none of its options, as an import tells.
async fn leave_out_unnamed(schema: &Schema, items: &mut [FillingOption], fills: &[Fill]) -> laravel::Result<()> {
    for (field, options) in choices_filled(schema, fills) {
        let cells = items.iter().filter_map(|item| item.cells.get(field));
        let named = OptionSet::naming(options, cells).await?;

        for item in items.iter_mut() {
            item.cells
                .retain(|filled, cell| filled != field || named.contains(cell.trim()));
        }
    }

    Ok(())
}

/// The fields that the options a form lists fill in, given those the choice had. A field it filled
/// in already is still told to be from the column it was imported from.
fn fills_listed(fields: Vec<NodeId>, saved: Option<&ChoiceOptions>) -> Vec<Fill> {
    let saved = saved.map(ChoiceOptions::fills).unwrap_or_default();

    fields
        .into_iter()
        .map(|node| match saved.iter().find(|fill| fill.node == node) {
            Some(fill) => fill.clone(),
            None => Fill { node, column: None },
        })
        .collect()
}

impl SetEdits {
    fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.removed.is_empty()
    }
}

impl Import {
    /// Has a choice of the repository's form take the import, and tells the options it goes by
    /// from then on, given those it had: it lists them itself until they are more than a schema
    /// lists, and an option set keeps them from then on, however many are left. Those that are new
    /// to a set get their ids from the schema. A set the choice had takes them as a change to its
    /// options. One that would be left with few of its rows is left for the import, which becomes the
    /// set of the choice, as it does for a choice that had none.
    pub(super) async fn take(
        &self,
        repository: &Repository,
        schema: &mut Schema,
        current: Option<ChoiceOptions>,
    ) -> laravel::Result<ChoiceOptions> {
        let import = OptionSet::query()
            .filter(OptionSet::id.eq(self.set) & OptionSet::repository_id.eq(repository.id))
            .filter(OptionSet::taken_at.is_null())
            // The imports that no choice took are deleted after a day: not while one takes it.
            .lock_for_update()
            .first()
            .await?
            .ok_or(ImportError::Gone)?;
        let (imported, _): (Vec<FillingOption>, Vec<i64>) =
            import.placed().await?.into_iter().map(Placed::apart).unzip();
        let filled = current.as_ref().map(ChoiceOptions::fills).unwrap_or_default();
        let fills = import.fills.settled(self.mode, filled);
        let gained: Vec<&NodeId> = import.fills.beyond(filled).map(|fill| &fill.node).collect();
        let is_filling = !import.fills.0.is_empty();

        let (had, kept) = match current {
            None => (Vec::new(), None),
            Some(ChoiceOptions::Inline { items, .. }) => (items, None),
            Some(ChoiceOptions::OptionSet { option_set_id, .. }) => {
                let set = OptionSet::find_or_fail(option_set_id).await?;
                let (had, places): (Vec<FillingOption>, Vec<i64>) =
                    set.placed().await?.into_iter().map(Placed::apart).unzip();

                (had, Some((set, places)))
            }
        };

        let is_listed = kept.is_none();
        let (mut options, kept) = match (self.mode, kept) {
            (ImportMode::Replace, kept) => (replaced(&had, imported, is_filling), kept),
            (ImportMode::Add, None) => {
                let added = added(&had, imported);

                ([had.clone(), added].concat(), None)
            }
            (ImportMode::Add, Some((set, places))) => {
                let set = set.extend(schema, &had, &places, &gained, imported).await?;

                import.delete().await?;

                return Ok(set.filling(fills));
            }
        };

        if is_listed && options.len() <= Schema::MAX_INLINE_OPTIONS {
            import.delete().await?;
            schema.tidy_cells(&mut options);
            leave_out_unnamed(schema, &mut options, &fills).await?;

            return Ok(ChoiceOptions::listing(options, fills));
        }

        if options.len() > OptionSet::MAX_OPTIONS {
            return Err(ImportError::TooManyOptions.into());
        }

        schema.identify(options.iter_mut().map(|kept| &mut kept.option))?;

        if let Some((set, places)) = kept
            && let Some(rewrite) = Rewrite::of(&had, &places, &options)
        {
            import.delete().await?;

            return Ok(set.rewrite(rewrite).await?.filling(fills));
        }

        // The import becomes the set of the choice. One it had is left to the revisions that
        // were published with it, or dropped once the draft no longer names it.
        Ok(import.hold(&options).await?.filling(fills))
    }
}

impl<'a> Rewrite<'a> {
    /// What it takes for a set that had options, each at its place, to have the others, in their
    /// order: none when the set would be left with rows it mostly has no use for. That is when
    /// fewer than half of the options are some it has as they are, or when those it has can't
    /// stay where they are, see `places`.
    fn of(had: &'a [FillingOption], places: &[i64], options: &'a [FillingOption]) -> Option<Self> {
        let held: HashMap<&OptionId, (&FillingOption, i64)> = had
            .iter()
            .zip(places)
            .map(|(kept, place)| (&kept.option.id, (kept, *place)))
            .collect();
        let anchors: Vec<Option<i64>> = options
            .iter()
            .map(|kept| held.get(&kept.option.id).map(|(_, place)| *place))
            .collect();
        let places = self::places(&anchors)?;

        let stays = |kept: &FillingOption| held.get(&kept.option.id).is_some_and(|(held, _)| *held == kept);
        let named: HashSet<&OptionId> = options.iter().map(|kept| &kept.option.id).collect();
        let changed = options
            .iter()
            .filter(|kept| held.contains_key(&kept.option.id) && !stays(kept));
        let removed = had.iter().filter(|kept| !named.contains(&kept.option.id));
        let added: Vec<(i64, &FillingOption)> = places
            .into_iter()
            .zip(options)
            .filter(|(_, kept)| !stays(kept))
            .collect();

        ((options.len() - added.len()) * 2 >= options.len()).then(|| Rewrite {
            retired: changed.chain(removed).map(|kept| kept.option.id.as_str()).collect(),
            added,
        })
    }

    fn is_empty(&self) -> bool {
        self.retired.is_empty() && self.added.is_empty()
    }
}

/// A place for each option of a list, given the place of those that have one already, which they
/// keep: the others go in the room between them, evenly, or before and after them all. None when
/// those that have a place come in another order, or leave no room for the ones between them.
fn places(anchors: &[Option<i64>]) -> Option<Vec<i64>> {
    let room = OptionSet::ROOM;
    let mut places = Vec::with_capacity(anchors.len());
    let mut floor = None;

    for run in anchors.chunk_by(|one, next| one.is_none() && next.is_none()) {
        if let [Some(place)] = run {
            if floor.is_some_and(|floor| *place <= floor) {
                return None;
            }

            places.push(*place);
            floor = Some(*place);
            continue;
        }

        let count = run.len() as i64;
        let ceiling = anchors.get(places.len() + run.len()).copied().flatten();
        let (first, step) = match (floor, ceiling) {
            (None, None) => (room, room),
            (Some(floor), None) => (floor + room, room),
            (None, Some(ceiling)) => (ceiling - room * count, room),
            (Some(floor), Some(ceiling)) => {
                let step = (ceiling - floor) / (count + 1);

                (floor + step, step)
            }
        };

        if step < 1 {
            return None;
        }

        places.extend((0..count).map(|place| first + step * place));
    }

    Some(places)
}

/// The options with the places a set that has no others gives them.
fn spaced<T>(options: &[T]) -> impl Iterator<Item = (i64, &T)> {
    (1..).map(|place| place * OptionSet::ROOM).zip(options)
}

/// The options of an import as a choice that had others takes them in their place. Each is the
/// option the choice had under the same value or, failing that, under the same label: it keeps
/// its id, and the rest is as the import has it. An import that has no value at all says nothing
/// of the values, which the options then keep, and one that isn't `filling` in any field says
/// nothing of what they fill in other fields with.
fn replaced(had: &[FillingOption], imported: Vec<FillingOption>, is_filling: bool) -> Vec<FillingOption> {
    let has_values = imported.iter().any(|kept| kept.option.value.is_some());
    let same = same(had, &imported);

    imported
        .into_iter()
        .zip(same)
        .map(
            |(FillingOption { option, cells }, same)| match same.map(|place| &had[place]) {
                None => FillingOption { option, cells },
                Some(same) => FillingOption {
                    option: ChoiceOption {
                        id: same.option.id.clone(),
                        label: option.label,
                        value: if has_values {
                            option.value
                        } else {
                            same.option.value.clone()
                        },
                    },
                    cells: if is_filling { cells } else { same.cells.clone() },
                },
            },
        )
        .collect()
}

/// For each option of an import, the place of the option a choice had that it stands for: the
/// one of the same value or, failing that, of the same label, when no other stands for it.
fn same(had: &[FillingOption], imported: &[FillingOption]) -> Vec<Option<usize>> {
    let places = || had.iter().map(|kept| &kept.option).enumerate();
    let imported = || imported.iter().map(|kept| &kept.option);
    let by_value: HashMap<&str, usize> = places()
        .filter_map(|(place, option)| Some((option.value.as_deref()?, place)))
        .collect();
    let by_label: HashMap<&str, usize> = places().map(|(place, option)| (option.label.as_str(), place)).collect();

    let mut same: Vec<Option<usize>> = imported()
        .map(|option| by_value.get(option.value.as_deref()?).copied())
        .collect();
    let mut taken: HashSet<usize> = same.iter().flatten().copied().collect();

    for (option, same) in imported().zip(&mut same) {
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
fn added(had: &[FillingOption], imported: Vec<FillingOption>) -> Vec<FillingOption> {
    let had = || had.iter().map(|kept| &kept.option);
    let labels: HashSet<&str> = had().map(|option| option.label.as_str()).collect();
    let values: HashSet<&str> = had().filter_map(|option| option.value.as_deref()).collect();

    imported
        .into_iter()
        .filter(|FillingOption { option, .. }| !labels.contains(option.label.as_str()))
        .filter(|FillingOption { option, .. }| !option.value.as_deref().is_some_and(|value| values.contains(value)))
        .collect()
}

/// The options of a choice as the database compares them to others: the set that keeps them and
/// the version it has them at, or those the choice lists itself, written out.
fn compared(options: &ChoiceOptions) -> laravel::Result<(Option<Uuid>, i32, String)> {
    let listed = |items: &[FillingOption]| {
        let listed: Vec<Listed> = (0..)
            .zip(items)
            .map(|(position, FillingOption { option, cells })| Listed {
                id: option.id.as_str(),
                label: &option.label,
                value: option.value.as_deref(),
                cells,
                position,
            })
            .collect();

        serde_json::to_string(&listed)
    };

    Ok(match options {
        ChoiceOptions::Inline { items, .. } => (None, 0, listed(items)?),
        ChoiceOptions::OptionSet {
            option_set_id, version, ..
        } => (Some(*option_set_id), *version, listed(&[])?),
    })
}

impl Placed {
    /// Whether the set has the option as it is given.
    fn is(&self, option: &ChoiceOption) -> bool {
        self.label == option.label && self.value == option.value
    }

    fn apart(self) -> (FillingOption, i64) {
        let option = ChoiceOption {
            id: self.id,
            label: self.label,
            value: self.value,
        };

        let cells = self.cells;

        (FillingOption { option, cells }, self.position)
    }
}

impl Fills {
    /// The fields a choice fills in once it takes an import that fills in these, given those it
    /// did: the ones of the import in their place, or along with them when it adds to the
    /// options. An import that fills in none leaves them as they are.
    fn settled(&self, mode: ImportMode, filled: &[Fill]) -> Vec<Fill> {
        if self.0.is_empty() {
            return filled.to_vec();
        }

        match mode {
            ImportMode::Replace => self.0.clone(),
            ImportMode::Add => filled.iter().chain(self.beyond(filled)).cloned().collect(),
        }
    }

    /// Those that are in none of the fields that are filled in already.
    fn beyond<'a>(&'a self, filled: &[Fill]) -> impl Iterator<Item = &'a Fill> {
        self.0
            .iter()
            .filter(|fill| !filled.iter().any(|had| had.node == fill.node))
    }
}

impl From<SetVersion> for Named {
    fn from(set: SetVersion) -> Self {
        Named {
            option_set_id: set.option_set_id,
            version: set.version,
        }
    }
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
            OptionChange::Refilled => PropertyChange::OptionFills { label },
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
        let had: Vec<FillingOption> = had.iter().cloned().map(FillingOption::from).collect();
        let imported: Vec<FillingOption> = imported.iter().map(ImportedOption::compared).collect();
        let count = imported.len();
        let kept = same(&had, &imported).into_iter().flatten().count();
        let added = added(&had, imported).len();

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
    /// The option as it is told from those a choice has: by its label and its value, without what it
    /// fills in other fields with, which an import may have a lot of.
    fn compared(&self) -> FillingOption {
        FillingOption {
            option: ChoiceOption {
                id: OptionId::default(),
                label: self.label.clone(),
                value: self.value.clone(),
            },
            cells: Cells::default(),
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
