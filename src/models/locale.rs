use laravel::lang;
use laravel::prelude::Enum;
use serde::{Deserialize, Serialize};

/// A language the application is translated into, by the code its file in `lang/` is named after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum Locale {
    #[default]
    #[serde(rename = "en-GB")]
    EnGb,
    #[serde(rename = "fr")]
    Fr,
}

impl Locale {
    pub const ALL: [Locale; 2] = [Locale::EnGb, Locale::Fr];

    /// The one that what is being answered is written in: until a user is known, the one their
    /// browser prefers.
    pub fn current() -> Self {
        let current = lang::locale();

        Self::ALL
            .into_iter()
            .find(|locale| locale.code() == current)
            .unwrap_or_default()
    }

    pub fn code(self) -> &'static str {
        match self {
            Locale::EnGb => "en-GB",
            Locale::Fr => "fr",
        }
    }
}
