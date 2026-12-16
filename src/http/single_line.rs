use laravel::validation::{Field, RuleError, ValidationRule};

use crate::text;

/// Checks that a field can stand for something wherever it is named, be it a list or the subject
/// of an email: it is written on one line, can be seen, and leaves the text around it as it is.
pub struct SingleLine;

impl ValidationRule for SingleLine {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(text) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        if text::breaks_the_line(text) {
            return Err(field.reject("The :attribute has to be on one line, without tabs or control characters."));
        }

        if text::is_invisible(text) {
            return Err(field.reject("The :attribute needs at least one visible character."));
        }

        Ok(())
    }
}
