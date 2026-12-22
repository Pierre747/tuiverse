//! Package metadata and file names are untrusted: they must not be able to
//! drive the terminal they are printed on.

/// Replaces control characters, and the invisible ones that reorder text.
pub fn printable(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\t' | '\n' => ' ',
            c if c.is_control() => '\u{fffd}',
            '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                '\u{fffd}'
            }
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::printable;

    #[test]
    fn neutralises_escape_sequences() {
        let s = printable("a\x1b]0;x\x07b\u{9b}2J\u{202e}é\n");
        assert!(!s.chars().any(char::is_control));
        assert!(!s.contains('\u{202e}'));
        assert!(s.ends_with("é "));
    }
}
