//! The Caverphone 2.0 encoder, Commons Codec's `Caverphone2`.

use super::Encoder;
use crate::error::Result;

/// The ten ones appended before the code is truncated, Commons Codec's
/// `TEN_1`.
const TEN_1: &str = "1111111111";

/// Encodes words into their Caverphone 2.0 code, Commons Codec's
/// `Caverphone2`.
///
/// Caverphone is tuned for matching English names from New Zealand; the code is
/// always exactly ten characters, padded with `1`s.
#[derive(Clone, Copy, Debug, Default)]
pub struct Caverphone2;

impl Caverphone2 {
    /// Creates the encoder, Commons Codec's no-argument constructor.
    pub const fn new() -> Self {
        Caverphone2
    }

    /// The Caverphone 2.0 code for `source`, Commons Codec's `encode`.
    pub fn encode(&self, source: &str) -> String {
        if source.is_empty() {
            return TEN_1.to_string();
        }

        // 1. Lowercase, then 2. drop anything that is not a-z.
        let mut text: String = source
            .to_lowercase()
            .chars()
            .filter(char::is_ascii_lowercase)
            .collect();

        // 2.5. Remove a final e.
        if text.ends_with('e') {
            text.pop();
        }

        // 3. Handle various start options.
        text = replace_prefix(&text, "cough", "cou2f");
        text = replace_prefix(&text, "rough", "rou2f");
        text = replace_prefix(&text, "tough", "tou2f");
        text = replace_prefix(&text, "enough", "enou2f");
        text = replace_prefix(&text, "trough", "trou2f");
        text = replace_prefix(&text, "gn", "2n");
        // End.
        text = replace_suffix(&text, "mb", "m2");

        // 4. Handle replacements.
        for (from, to) in [
            ("cq", "2q"),
            ("ci", "si"),
            ("ce", "se"),
            ("cy", "sy"),
            ("tch", "2ch"),
            ("c", "k"),
            ("q", "k"),
            ("x", "k"),
            ("v", "f"),
            ("dg", "2g"),
            ("tio", "sio"),
            ("tia", "sia"),
            ("d", "t"),
            ("ph", "fh"),
            ("b", "p"),
            ("sh", "s2"),
            ("z", "s"),
        ] {
            text = text.replace(from, to);
        }
        text = replace_prefix(&text, "a", "A");
        text = replace_prefix(&text, "e", "A");
        text = replace_prefix(&text, "i", "A");
        text = replace_prefix(&text, "o", "A");
        text = replace_prefix(&text, "u", "A");
        text = replace_chars(&text, "aeiou", "3");
        text = text.replace('j', "y");
        text = replace_prefix(&text, "y3", "Y3");
        text = replace_prefix(&text, "y", "A");
        text = text.replace('y', "3");
        text = text.replace("3gh3", "3kh3");
        text = text.replace("gh", "22");
        text = text.replace('g', "k");
        text = collapse(&text, 's', 'S');
        text = collapse(&text, 't', 'T');
        text = collapse(&text, 'p', 'P');
        text = collapse(&text, 'k', 'K');
        text = collapse(&text, 'f', 'F');
        text = collapse(&text, 'm', 'M');
        text = collapse(&text, 'n', 'N');
        text = text.replace("w3", "W3");
        text = text.replace("wh3", "Wh3");
        text = replace_suffix(&text, "w", "3");
        text = text.replace('w', "2");
        text = replace_prefix(&text, "h", "A");
        text = text.replace('h', "2");
        text = text.replace("r3", "R3");
        text = replace_suffix(&text, "r", "3");
        text = text.replace('r', "2");
        text = text.replace("l3", "L3");
        text = replace_suffix(&text, "l", "3");
        text = text.replace('l', "2");

        // 5. Handle removals.
        text = text.replace('2', "");
        text = replace_suffix(&text, "3", "A");
        text = text.replace('3', "");

        // 6. Append ten ones, 7. and keep the first ten characters.
        text.push_str(TEN_1);
        text.truncate(TEN_1.len());
        text
    }
}

/// Replaces `from` at the start of `text`, or returns `text` unchanged.
fn replace_prefix(text: &str, from: &str, to: &str) -> String {
    match text.strip_prefix(from) {
        Some(rest) => format!("{to}{rest}"),
        None => text.to_string(),
    }
}

/// Replaces `from` at the end of `text`, or returns `text` unchanged.
fn replace_suffix(text: &str, from: &str, to: &str) -> String {
    match text.strip_suffix(from) {
        Some(rest) => format!("{rest}{to}"),
        None => text.to_string(),
    }
}

/// Replaces every character in `from` with `to`, Commons Codec's
/// `replaceAll("[aeiou]", ...)`.
fn replace_chars(text: &str, from: &str, to: &str) -> String {
    text.chars()
        .map(|character| {
            if from.contains(character) {
                to.to_string()
            } else {
                character.to_string()
            }
        })
        .collect()
}

/// Replaces each maximal run of `character` with `replacement`, Commons Codec's
/// `replaceAll("s+", ...)`.
fn collapse(text: &str, character: char, replacement: char) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous_was_run = false;
    for current in text.chars() {
        if current == character {
            if !previous_was_run {
                out.push(replacement);
            }
            previous_was_run = true;
        } else {
            out.push(current);
            previous_was_run = false;
        }
    }
    out
}

impl Encoder for Caverphone2 {
    fn encode(&self, value: &str) -> Result<String> {
        Ok(self.encode(value))
    }

    fn clone_box(&self) -> Box<dyn Encoder> {
        Box::new(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The expected codes below were verified against Apache Commons Codec
    // 1.17.1 by `tools/phonetic/java_oracle.sh`.
    #[test]
    fn encodes_the_documented_examples() {
        let caverphone = Caverphone2::new();
        assert_eq!(caverphone.encode("Stevenson"), "STFNSN1111");
        assert_eq!(caverphone.encode("Peter"), "PTA1111111");
    }

    #[test]
    fn pads_and_truncates_to_ten() {
        let caverphone = Caverphone2::new();
        assert_eq!(caverphone.encode(""), TEN_1);
        assert_eq!(caverphone.encode("123").len(), 10);
        assert_eq!(caverphone.encode("Lee").len(), 10);
    }
}
