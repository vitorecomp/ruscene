//! A text-file dictionary, Lucene's suggest `FileDictionary`.
//!
//! One entry per line, with fields separated by a delimiter (a tab by default):
//!
//! ```text
//! suggestion
//! suggestion <delim> weight
//! suggestion <delim> weight <delim> payload
//! ```
//!
//! Weights default to `1`. Payloads are enabled by the *first* line: a later
//! line that omits the payload field gets an empty one, and a line with an
//! explicit payload when the first line had none is ignored. A line with more
//! than three fields is an error. Like Lucene's `readWeight`, a weight that is
//! not an integer is parsed as a floating-point number and truncated.

use std::io::BufRead;

use crate::error::{Error, Result};

use super::input::{InputEntry, InputIterator};

/// The default field separator, a tab, Lucene's `DEFAULT_FIELD_DELIMITER`.
pub const DEFAULT_FIELD_DELIMITER: char = '\t';

/// A dictionary backed by a text file, Lucene's `FileDictionary`.
///
/// The whole file is parsed once, so the dictionary can be iterated, cloned and
/// shared; Lucene streams it instead.
#[derive(Clone, Debug, Default)]
pub struct FileDictionary {
    entries: Vec<InputEntry>,
    cursor: usize,
    has_payloads: bool,
}

impl FileDictionary {
    /// Parses `text` with the default tab delimiter.
    pub fn parse(text: &str) -> Result<Self> {
        Self::parse_with_delimiter(text, DEFAULT_FIELD_DELIMITER)
    }

    /// Parses `text`, splitting each line on `delimiter`.
    pub fn parse_with_delimiter(text: &str, delimiter: char) -> Result<Self> {
        Self::read_with_delimiter(text.as_bytes(), delimiter)
    }

    /// Reads a dictionary from `reader` with the default tab delimiter.
    pub fn read<R: BufRead>(reader: R) -> Result<Self> {
        Self::read_with_delimiter(reader, DEFAULT_FIELD_DELIMITER)
    }

    /// Reads a dictionary from `reader`, splitting each line on `delimiter`.
    pub fn read_with_delimiter<R: BufRead>(mut reader: R, delimiter: char) -> Result<Self> {
        let mut text = String::new();
        reader
            .read_to_string(&mut text)
            .map_err(|error| Error::illegal_argument(format!("reading dictionary: {error}")))?;
        Self::from_lines(&text, delimiter)
    }

    fn from_lines(text: &str, delimiter: char) -> Result<Self> {
        let mut entries = Vec::new();
        let mut has_payloads = false;
        for (index, line) in text.lines().enumerate() {
            let fields = split_fields(line, delimiter);
            if fields.is_empty() {
                return Err(Error::illegal_argument(format!(
                    "no fields in line (each field is empty): {line:?}"
                )));
            }
            if fields.len() > 3 {
                return Err(Error::illegal_argument(format!(
                    "More than 3 fields in one line: {line}"
                )));
            }
            let term = fields[0].to_string();
            let weight = if fields.len() == 1 {
                1
            } else {
                parse_weight(fields[1])?
            };
            // Only the first line decides whether payloads are enabled; a
            // payload field on a later line is then ignored, as in Lucene.
            if index == 0 {
                has_payloads = fields.len() == 3;
            }
            let payload = if has_payloads {
                Some(if fields.len() == 3 {
                    fields[2].as_bytes().to_vec()
                } else {
                    // Payloads are enabled but this line has no payload field:
                    // an empty payload.
                    Vec::new()
                })
            } else {
                None
            };
            entries.push(InputEntry {
                term,
                weight,
                payload,
                contexts: None,
            });
        }
        Ok(FileDictionary {
            entries,
            cursor: 0,
            has_payloads,
        })
    }

    /// The parsed entries.
    pub fn entries(&self) -> &[InputEntry] {
        &self.entries
    }

    /// How many entries the file held.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the file held no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Splits a line on `delimiter` the way Java's `String.split` does: on every
/// separator, with trailing empty fields dropped. An empty line is the one
/// special case — with no separator to match, Java returns the line itself.
fn split_fields(line: &str, delimiter: char) -> Vec<&str> {
    if line.is_empty() {
        return vec![""];
    }
    let mut fields: Vec<&str> = line.split(delimiter).collect();
    while fields.last() == Some(&"") {
        fields.pop();
    }
    fields
}

/// Parses a weight the way Lucene does: an integer if possible, otherwise a
/// float truncated toward zero.
fn parse_weight(field: &str) -> Result<i64> {
    if let Ok(weight) = field.parse::<i64>() {
        return Ok(weight);
    }
    if let Ok(weight) = field.parse::<f64>() {
        return Ok(weight as i64);
    }
    Err(Error::illegal_argument(format!("invalid weight: {field}")))
}

impl InputIterator for FileDictionary {
    fn next(&mut self) -> Result<Option<InputEntry>> {
        let entry = self.entries.get(self.cursor).cloned();
        if entry.is_some() {
            self.cursor += 1;
        }
        Ok(entry)
    }

    fn has_payloads(&self) -> bool {
        self.has_payloads
    }

    fn has_contexts(&self) -> bool {
        false
    }
}

/// A dictionary of terms for a suggester or spell checker, Lucene's
/// `spell.Dictionary`.
pub trait Dictionary {
    /// An iterator over the dictionary's entries.
    fn entry_iterator(&self) -> Box<dyn InputIterator>;
}

impl Dictionary for FileDictionary {
    fn entry_iterator(&self) -> Box<dyn InputIterator> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_three_field_forms() {
        let dictionary = FileDictionary::parse("apple\nbanana\t3\ncherry\t5\tripe\n").unwrap();
        assert_eq!(dictionary.len(), 3);
        assert!(!dictionary.is_empty());

        let entries = dictionary.entries();
        assert_eq!(entries[0], InputEntry::new("apple", 1));
        assert_eq!(entries[1], InputEntry::new("banana", 3));
        // The first line had no payload, so payloads stay disabled.
        assert!(entries[2].payload.is_none());
        assert!(!dictionary.has_payloads());
    }

    #[test]
    fn first_line_enables_payloads() {
        let mut dictionary =
            FileDictionary::parse("cherry\t5\tripe\napple\t2\nplum\t1\tjuicy\n").unwrap();
        assert!(dictionary.has_payloads());
        let first = dictionary.next().unwrap().unwrap();
        assert_eq!(first.payload.as_deref(), Some(&b"ripe"[..]));
        // A later line with no payload field gets an empty payload.
        let second = dictionary.next().unwrap().unwrap();
        assert_eq!(second.weight, 2);
        assert_eq!(second.payload.as_deref(), Some(&b""[..]));
        let third = dictionary.next().unwrap().unwrap();
        assert_eq!(third.payload.as_deref(), Some(&b"juicy"[..]));
        assert!(dictionary.next().unwrap().is_none());
    }

    #[test]
    fn a_suggestion_may_contain_the_other_kind_of_space() {
        let dictionary = FileDictionary::parse("word1 word2\t100\tpayload1\nword3\t101\n").unwrap();
        assert_eq!(dictionary.entries()[0].term, "word1 word2");
        assert_eq!(dictionary.entries()[0].weight, 100);
        assert_eq!(dictionary.entries()[1].term, "word3");
    }

    #[test]
    fn float_weights_are_truncated() {
        let dictionary = FileDictionary::parse("apple\t2.9\nbanana\t-1.5\n").unwrap();
        assert_eq!(dictionary.entries()[0].weight, 2);
        assert_eq!(dictionary.entries()[1].weight, -1);
    }

    #[test]
    fn trailing_delimiters_are_dropped() {
        // Java's split drops trailing empty fields, so this is a two-field line
        // and its weight is read.
        let dictionary = FileDictionary::parse("apple\t7\t\n").unwrap();
        assert_eq!(dictionary.entries()[0].weight, 7);
        assert!(!dictionary.has_payloads());
    }

    #[test]
    fn an_empty_line_alone_is_a_term() {
        // `String::lines` never yields a trailing empty line, matching Java's
        // `readLine`; interior blank lines become empty terms, as in Lucene.
        let dictionary = FileDictionary::parse("apple\n\nbanana\n").unwrap();
        assert_eq!(dictionary.len(), 3);
        assert_eq!(dictionary.entries()[1].term, "");
    }

    #[test]
    fn more_than_three_fields_is_an_error() {
        let error = FileDictionary::parse("apple\t1\tx\textra\n").unwrap_err();
        assert!(
            error.to_string().contains("More than 3 fields"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn a_bad_weight_is_an_error() {
        let error = FileDictionary::parse("apple\theavy\n").unwrap_err();
        assert!(
            error.to_string().contains("invalid weight"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn a_custom_delimiter_is_honoured() {
        let dictionary = FileDictionary::parse_with_delimiter("apple|7|ripe\n", '|').unwrap();
        assert_eq!(dictionary.entries()[0].term, "apple");
        assert_eq!(dictionary.entries()[0].weight, 7);
        assert_eq!(
            dictionary.entries()[0].payload.as_deref(),
            Some(&b"ripe"[..])
        );
    }

    #[test]
    fn reads_from_a_reader() {
        let reader = std::io::Cursor::new(b"apple\t2\n".to_vec());
        let dictionary = FileDictionary::read(reader).unwrap();
        assert_eq!(dictionary.entries()[0], InputEntry::new("apple", 2));
    }

    #[test]
    fn dictionary_trait_hands_out_a_fresh_iterator() {
        let dictionary = FileDictionary::parse("apple\t2\n").unwrap();
        let mut first = dictionary.entry_iterator();
        let mut second = dictionary.entry_iterator();
        assert_eq!(first.next().unwrap().unwrap().weight, 2);
        // Each iterator starts over.
        assert_eq!(second.next().unwrap().unwrap().weight, 2);
        assert!(second.next().unwrap().is_none());
    }
}
