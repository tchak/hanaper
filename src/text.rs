//! What a text has to be to stand for something wherever it is named, be it a list or the subject
//! of an email: written on one line, with something to see, and leaving the text around it as it
//! is. What is typed and what is imported are held to the same.

/// Whether the text has something that ends a line, controls a device, or turns the direction of
/// the text that follows.
pub fn breaks_the_line(text: &str) -> bool {
    text.chars().any(|character| {
        character.is_control()
            || matches!(character, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    })
}

/// Whether the text shows nothing: it is made of spaces and of the characters that Unicode has
/// nothing shown for, if of anything. Among others they have their use, such as joining the parts
/// of an emoji.
pub fn is_invisible(text: &str) -> bool {
    text.chars().all(|character| {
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
    })
}

/// Whether the text holds a web address that says it is one. A bare domain isn't told from a word
/// with a dot in it.
pub fn holds_an_address(text: &str) -> bool {
    let text = text.to_lowercase();

    text.contains("://") || text.contains("www.")
}

/// The name without what a file system or a header could choke on.
pub fn file_safe(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            character if character.is_control() => ' ',
            character => character,
        })
        .collect();

    safe.trim().chars().take(80).collect()
}
