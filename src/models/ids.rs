//! The ids of what a form names: its nodes and options, which its schema hands out, and the rows
//! and items of an application, which the application does. They are all made by `nth_id`, each
//! from a counter of its own.

use std::fmt;
use std::ops::RangeInclusive;

use laravel::Newtype;
use serde::{Deserialize, Serialize};

/// Names a node within its repository: the same node keeps its id from revision to revision and
/// in a duplicate of the repository.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct NodeId(String);

/// Names an option of a choice, the way a `NodeId` names a node.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct OptionId(String);

/// Names a row of a repetition within its application, in the same format as the ids of the
/// schema. The application hands it out, and it stays the row's whatever it is moved to.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct RowId(String);

/// Names an item of a field that holds several, such as a file, the way a `RowId` names a row.
/// Rows and items are counted together, so no item has the id of a row.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct ItemId(String);

impl NodeId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for NodeId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl OptionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_unassigned(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<String> for OptionId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

impl fmt::Display for OptionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl RowId {
    /// The id for the nth row or item the application hands out.
    pub fn nth(sequence: u64) -> Option<RowId> {
        nth_id(sequence).map(RowId)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for RowId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

impl fmt::Display for RowId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl ItemId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for ItemId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

const ID_ALPHABET: &[u8; 30] = b"0123456789bcdfghjkmnpqrstvwxyz";
const ID_LETTERS: &[u8] = ID_ALPHABET.split_at(10).1;
/// How long an id is: the first ones are the shortest, and they get longer as those of a length
/// run out. A form of a few nodes has short ids, and one whose choices import their options
/// by the tens of thousands, again and again, still has billions to hand out.
const ID_LENGTHS: RangeInclusive<u32> = 4..=7;
/// Shares no factor with how many ids there are of any length, so stepping by it reaches every
/// id of a length once.
const ID_STRIDE: u64 = 10_012_151;
const ID_OFFSET: u64 = 5_436_563;

/// How many ids there are of a length: a letter, then letters or digits.
const fn ids_of(length: u32) -> u64 {
    20 * 30u64.pow(length - 1)
}

/// The id for the nth one handed out, from a counter of its own: `cbms`, `r574`, `dzvh`… Those of a length are numbered in a fixed
/// order that looks like none, so the lengths, the stride and the offset can never change. The
/// leading letter keeps an id from being read as a number.
pub fn nth_id(sequence: u64) -> Option<String> {
    // Its place among the ids of its length, once those of the lengths before are counted out.
    let mut place = sequence;

    for length in ID_LENGTHS {
        let ids = ids_of(length);

        if place >= ids {
            place -= ids;
            continue;
        }

        let mut rest = (place * ID_STRIDE + ID_OFFSET) % ids;
        let mut id = vec![0; length as usize];

        for character in id[1..].iter_mut().rev() {
            *character = ID_ALPHABET[(rest % 30) as usize];
            rest /= 30;
        }
        id[0] = ID_LETTERS[rest as usize];

        return Some(id.into_iter().map(char::from).collect());
    }

    None
}
