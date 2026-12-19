use std::str::FromStr;

use laravel::config::Section;
use laravel::time::tz::TimeZone;

/// What the documents the application makes, such as the PDF of an application, are written in.
#[derive(Debug, Clone, Section)]
pub struct Documents {
    /// The time zone a document's times are written in, such as `Europe/Paris`: UTC unless it is
    /// set. A page shows them in the time zone of the browser instead, which a document can't.
    #[env("APP_TIMEZONE")]
    pub time_zone: DocumentTimeZone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocumentTimeZone(pub TimeZone);

impl Default for DocumentTimeZone {
    fn default() -> Self {
        DocumentTimeZone(TimeZone::UTC)
    }
}

impl FromStr for DocumentTimeZone {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        TimeZone::get(name)
            .map(DocumentTimeZone)
            .map_err(|_| format!("expected a time zone of the IANA database, such as `Europe/Paris`, not `{name}`"))
    }
}
