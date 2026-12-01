//! Shared helpers for the Soundex encoders, Commons Codec's `SoundexUtils`.
//!
//! Only the pieces the encoders need are ported: [`clean`], which strips the
//! input down to uppercase letters, and [`difference_encoded`], which counts the
//! shared leading characters of two codes.

/// Strips `value` down to its letters and uppercases them, Commons Codec's
/// `SoundexUtils.clean`.
///
/// Non-letter characters are dropped; an input with no letters becomes empty.
/// Java's `Character.isLetter` and `String.toUpperCase(Locale.ENGLISH)` are
/// Unicode-aware, so a non-ASCII letter survives here too and is then rejected
/// by the encoders' `A`-based table lookups.
pub fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_alphabetic())
        .flat_map(char::to_uppercase)
        .collect()
}

/// Counts the leading characters two encoded values share, Commons Codec's
/// `SoundexUtils.differenceEncoded`.
pub fn difference_encoded(first: &str, second: &str) -> usize {
    first
        .chars()
        .zip(second.chars())
        .take_while(|(left, right)| left == right)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_keeps_only_letters_uppercased() {
        assert_eq!(clean("Robert"), "ROBERT");
        assert_eq!(clean("R163"), "R");
        assert_eq!(clean("  Ru-pert! "), "RUPERT");
        assert_eq!(clean(""), "");
        assert_eq!(clean("123"), "");
    }

    #[test]
    fn difference_counts_leading_matches() {
        assert_eq!(difference_encoded("R163", "R163"), 4);
        assert_eq!(difference_encoded("R163", "R200"), 1);
        assert_eq!(difference_encoded("ABC", "XYZ"), 0);
        assert_eq!(difference_encoded("A", "AB"), 1);
    }
}
