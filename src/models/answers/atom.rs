use laravel::db;
use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use super::ApplicationChangeset;
use crate::models::schema::{ChoiceOption, NodeId, OptionId, Unit};
use crate::models::{Application, ItemId, RowId, User};

/// What an atom says, which its key tells apart: see `ApplicationAtom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AtomKind {
    /// The answer to a field.
    Value,
    /// That a row of a repetition exists, and where it goes.
    Row,
}

/// The data of an atom, in the shape its kind gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(untagged)]
pub enum AtomData {
    Row(RowMarker),
    Value(Answer),
}

/// Marks that a row exists and holds its place, and is its tombstone once it is deleted. The
/// values of a deleted row are left as they are, out of reach without it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowMarker {
    /// Sorts between the positions of the row's neighbours, so a row is added or moved by writing
    /// its marker alone. Rows of the same position go by their ids.
    pub position: String,
    pub deleted: bool,
}

/// An answer, in the type its node had when it was written: it is cast to the type the node
/// has when it is read, see `Answer::shown_as`, and never written again to be. A field that is
/// cleared has an answer with no value, which overrides main in a buffer and keeps the record of
/// the clearing on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Answer {
    Text {
        value: Option<String>,
    },
    TextLong {
        value: Option<String>,
    },
    Integer {
        /// None for a number written while its node had no unit: it is counted in the node's first.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<Unit>,
        value: Option<i64>,
    },
    Float {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<Unit>,
        value: Option<f64>,
    },
    Date {
        value: Option<civil::Date>,
    },
    #[serde(rename = "datetime")]
    DateTime {
        value: Option<civil::DateTime>,
    },
    Boolean {
        value: Option<bool>,
    },
    /// The option as it was picked, with its label and value, which a choice is read by when no
    /// catalogue is at hand.
    Choice {
        value: Option<ChoiceOption>,
    },
    ChoiceList {
        value: Option<Vec<ChoiceOption>>,
    },
}

/// What filled a field in, other than its editor. It tells where the answer came from, and not
/// what the choice is now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, db::Json)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum FilledFrom {
    /// The option that was picked of a choice.
    Option { node: NodeId, option: OptionId },
    /// The link the application was started from: see `LinkAnswers`.
    Query,
}

/// What a field was filled in with, whatever its editor made of it since, and from what.
#[derive(Clone, Debug, PartialEq)]
pub struct Filling {
    /// An answer with no value when the option has nothing for the field.
    pub with: Answer,
    pub from: FilledFrom,
}

/// One thing written to an application: the answer to a field, or the marker of a row. Its key
/// is its node, its row for one in a repetition, and its item. It is written in its changeset,
/// which it never leaves: merging the changeset puts it on main from the changeset's sequence,
/// `since`, until a later merge replaces it, `until`.
#[model]
pub struct ApplicationAtom {
    pub id: Uuid,
    pub application_id: Uuid,
    /// The buffer it is written in, then the merge that brought it to main.
    pub changeset_id: Uuid,
    /// Who last wrote it, if a user did.
    pub written_by_id: Option<Uuid>,
    pub node_id: NodeId,
    pub row_id: Option<RowId>,
    pub item_id: Option<ItemId>,
    pub kind: AtomKind,
    pub data: AtomData,
    /// The last answer something other than the editor filled the field in with, and what it was.
    /// An atom of a buffer that didn't fill it in has none of its own: see `ApplicationChangeset::written`.
    pub filled: Option<Answer>,
    pub filled_from: Option<FilledFrom>,
    /// What the client named a row it created by, until the buffer is merged.
    pub lid: Option<Uuid>,
    /// The atom of main it was written over, as its editor was shown it.
    pub replaces_id: Option<Uuid>,
    /// The sequence of main its editor was shown when they last wrote it.
    #[default]
    pub base: i32,
    pub since: Option<i32>,
    pub until: Option<i32>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub application: BelongsTo<Application>,
    #[belongs_to]
    pub changeset: BelongsTo<ApplicationChangeset>,
    #[belongs_to]
    pub written_by: BelongsTo<Option<User>>,
}

impl ApplicationAtom {
    pub fn filling(&self) -> Option<Filling> {
        Some(Filling {
            with: self.filled.clone()?,
            from: self.filled_from.clone()?,
        })
    }
}

impl AtomData {
    pub fn kind(&self) -> AtomKind {
        match self {
            AtomData::Row(_) => AtomKind::Row,
            AtomData::Value(_) => AtomKind::Value,
        }
    }
}
