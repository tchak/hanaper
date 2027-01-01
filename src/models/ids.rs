//! The ids of what a form names: its nodes and options, which its schema hands out, and the rows
//! and items of an application, which the application does. They are all made by `nth_id`, each
//! from a counter of its own.
//!
//! Repositories and applications have ids in the same format, which people name them by: see
//! `ShortId`.

use std::fmt;
use std::ops::RangeInclusive;

use hmac::{Hmac, KeyInit, Mac};
use laravel::{Newtype, db};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::config::short_ids::ShortIds;
use crate::models::{Application, Repository};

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

/// Names a repository or an application to people, who can read it out or write it down, where its
/// UUID is its key. Unlike the other ids, it doesn't tell how many there were before it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Newtype)]
#[serde(transparent)]
pub struct ShortId(String);

/// What has short ids. Each is numbered on its own, and the same number gives them different ids.
#[derive(Clone, Copy, Debug)]
pub enum Numbered {
    Repositories,
    Applications,
}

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

impl ShortId {
    /// The id for what is about to be created. Numbers are never given back, and those whose id is
    /// taken are passed over: that only happens once the key of `ShortIds` has changed.
    pub(super) async fn next(numbered: Numbered) -> laravel::Result<ShortId> {
        loop {
            let sequence = match numbered {
                Numbered::Repositories => db::query!("SELECT nextval('repository_short_ids')"),
                Numbered::Applications => db::query!("SELECT nextval('application_short_ids')"),
            };
            let sequence: i64 = sequence
                .use_write_connection()
                .scalar()
                .await?
                .ok_or_else(|| laravel::Error::msg("the sequence gave no number"))?;
            let id = ShortId::nth(numbered, sequence.try_into()?)
                .ok_or_else(|| laravel::Error::msg("there are no short ids left"))?;

            let is_taken = match numbered {
                Numbered::Repositories => {
                    Repository::query()
                        .filter(Repository::short_id.eq(&id))
                        .exists()
                        .await?
                }
                Numbered::Applications => {
                    Application::query()
                        .filter(Application::short_id.eq(&id))
                        .exists()
                        .await?
                }
            };

            if !is_taken {
                return Ok(id);
            }
        }
    }

    /// The id for the nth one numbered. Who doesn't have the key of `ShortIds` can't tell the number
    /// from it, only how many characters it took.
    pub fn nth(numbered: Numbered, sequence: u64) -> Option<ShortId> {
        let config = laravel::config();
        let key = &config.section::<ShortIds>().key;

        id_at(sequence, |place, length| encrypt(key, numbered, place, length)).map(ShortId)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ShortId {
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
/// order that looks like none, so the lengths, the stride and the offset can never change.
pub fn nth_id(sequence: u64) -> Option<String> {
    id_at(sequence, |place, length| {
        (place * ID_STRIDE + ID_OFFSET) % ids_of(length)
    })
}

/// The id for the nth one handed out, when `shuffle` tells which of the ids of a length comes at a
/// place: each of them at one place only. The leading letter keeps an id from being read as a number.
fn id_at(sequence: u64, shuffle: impl Fn(u64, u32) -> u64) -> Option<String> {
    // Its place among the ids of its length, once those of the lengths before are counted out.
    let mut place = sequence;

    for length in ID_LENGTHS {
        let ids = ids_of(length);

        if place >= ids {
            place -= ids;
            continue;
        }

        let mut rest = shuffle(place, length);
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

const ENCRYPTION_ROUNDS: u8 = 10;

/// Which of the ids of a length comes at a place, in an order only the key tells. It is a Feistel
/// network, which gives each number of so many bits another one of them: as there are more of those
/// than ids, it goes again until it falls on an id.
fn encrypt(key: &str, numbered: Numbered, place: u64, length: u32) -> u64 {
    let keyed = Hmac::<Sha256>::new_from_slice(key.as_bytes())
        .expect("a key can be of any length")
        .chain_update(match numbered {
            Numbered::Repositories => b"repositories",
            Numbered::Applications => b"applications",
        })
        .chain_update(length.to_be_bytes());
    let half = (u64::BITS - (ids_of(length) - 1).leading_zeros()).div_ceil(2);
    let mask = (1 << half) - 1;
    let mut number = place;

    loop {
        let (mut left, mut right) = (number >> half, number & mask);

        for round in 0..ENCRYPTION_ROUNDS {
            let digest = keyed
                .clone()
                .chain_update([round])
                .chain_update(right.to_be_bytes())
                .finalize()
                .into_bytes();
            let scrambled = digest.iter().take(8).fold(0, |bits, byte| bits << 8 | u64::from(*byte));

            (left, right) = (right, left ^ (scrambled & mask));
        }

        number = left << half | right;

        if number < ids_of(length) {
            return number;
        }
    }
}
