use std::str::FromStr;

use laravel::config::Section;
use serde::Serialize;

#[derive(Debug, Clone, Section)]
pub struct Appearance {
    /// The look of every page: `default` or `france`.
    #[env("APP_THEME")]
    pub theme: Theme,
}

/// A set of values for the design tokens in `resources/css/`, chosen by the root view's `data-theme`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Default,
    France,
}

impl FromStr for Theme {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "default" => Ok(Self::Default),
            "france" => Ok(Self::France),
            _ => Err("expected `default` or `france`".into()),
        }
    }
}
