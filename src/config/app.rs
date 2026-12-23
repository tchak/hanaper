use laravel::config::app::App;
use laravel::config::{self, Env};

use crate::language;

/// The application speaks its source language, unless told otherwise or asked for another.
#[config::section]
fn app(env: &Env) -> App {
    let locale = |variable| env.get(variable).unwrap_or_else(|| language::SOURCE.to_owned());

    App {
        locale: locale("APP_LOCALE"),
        fallback_locale: locale("APP_FALLBACK_LOCALE"),
        ..App::from_env(env)
    }
}
