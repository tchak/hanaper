use laravel::validation::{Field, RuleError, ValidationRule};

use crate::text;

/// Checks that a name holds no web address: it goes in the subject of the emails that invite
/// people, where the address would be a link that seems to be ours.
pub struct NoAddress;

impl ValidationRule for NoAddress {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.and_then(|value| value.as_str()) {
            Some(text) if text::holds_an_address(text) => Err(field.reject("The :attribute can't hold a web address.")),
            _ => Ok(()),
        }
    }
}
