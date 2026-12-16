use laravel::validation::{Field, RuleError, ValidationRule};

/// Checks that a field can stand for something wherever it is named, be it a list or the subject
/// of an email: it is written on one line, can be seen, and leaves the text around it as it is.
pub struct SingleLine;

impl ValidationRule for SingleLine {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(text) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        if text.chars().any(breaks_the_line) {
            return Err(field.reject("The :attribute has to be on one line, without tabs or control characters."));
        }

        if text.chars().all(is_invisible) {
            return Err(field.reject("The :attribute needs at least one visible character."));
        }

        Ok(())
    }
}

/// What ends a line, controls a device, or turns the direction of the text that follows.
fn breaks_the_line(character: char) -> bool {
    character.is_control()
        || matches!(character, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Spaces, and the characters that Unicode has nothing shown for. Among others they have their
/// use, such as joining the parts of an emoji.
fn is_invisible(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '\u{ad}'
                | '\u{34f}'
                | '\u{61c}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2060}'..='\u{206f}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}
