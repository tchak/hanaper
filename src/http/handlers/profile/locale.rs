use laravel::lang;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::Notice;
use crate::http::handlers::profile;
use crate::models::{Locale, User};

#[laravel::input]
#[validate(authenticated)]
pub struct LocaleChange {
    #[validate(required, label = "language")]
    locale: Locale,
}

/// Changes the language the user reads the application in, and is written to in.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<LocaleChange>,
) -> laravel::Result<Redirect> {
    update!(user { locale: input.locale }).await?;

    // The notice is read in the new language.
    lang::set_locale(input.locale.code());
    Notice::LanguageChanged.flash()?;

    Ok(redirect!(profile::show))
}
