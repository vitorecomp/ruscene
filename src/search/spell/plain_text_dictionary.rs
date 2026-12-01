//! A dictionary read from a newline-delimited text, Lucene's
//! `search.spell.PlainTextDictionary`.

use super::Dictionary;
use crate::suggest::{InputIterator, InputIteratorWrapper};

/// A dictionary whose terms are the non-empty lines of a source, Lucene's
/// `search.spell.PlainTextDictionary`.
///
/// Lucene reads the file lazily and closes it at the end; this port keeps the
/// lines in memory, which lets a dictionary be cloned, inspected and iterated
/// more than once. Every term weighs `1`, exactly as Lucene's wrapper assigns.
#[derive(Clone, Debug)]
pub struct PlainTextDictionary {
    lines: Vec<String>,
}

impl PlainTextDictionary {
    /// Parses newline-delimited text into a dictionary.
    ///
    /// A trailing carriage return is stripped, so CRLF input works. Empty lines
    /// are skipped, matching Lucene's reader, which would treat them as an empty
    /// term; they are of no use to a spell checker.
    pub fn parse(text: &str) -> Self {
        let lines = text
            .lines()
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();
        PlainTextDictionary { lines }
    }

    /// The dictionary's terms, in file order.
    pub fn terms(&self) -> &[String] {
        &self.lines
    }

    /// Whether the dictionary has no terms.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The number of terms.
    pub fn len(&self) -> usize {
        self.lines.len()
    }
}

impl Dictionary for PlainTextDictionary {
    fn entry_iterator(&self) -> Box<dyn InputIterator> {
        Box::new(InputIteratorWrapper::new(self.lines.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_one_term_per_line() {
        let dictionary = PlainTextDictionary::parse("apple\nbanana\ncherry\n");
        assert_eq!(dictionary.len(), 3);
        assert_eq!(dictionary.terms(), ["apple", "banana", "cherry"]);

        let mut iterator = dictionary.entry_iterator();
        let first = iterator.next().unwrap().unwrap();
        assert_eq!(first.term, "apple");
        // Lucene's wrapper weighs every term one.
        assert_eq!(first.weight, 1);
        assert_eq!(iterator.next().unwrap().unwrap().term, "banana");
        assert_eq!(iterator.next().unwrap().unwrap().term, "cherry");
        assert!(iterator.next().unwrap().is_none());
        assert!(!iterator.has_payloads());
        assert!(!iterator.has_contexts());
    }

    #[test]
    fn skips_empty_lines_and_strips_carriage_returns() {
        let dictionary = PlainTextDictionary::parse("apple\r\n\nbanana\n");
        assert_eq!(dictionary.terms(), ["apple", "banana"]);
    }

    #[test]
    fn an_empty_source_is_empty() {
        assert!(PlainTextDictionary::parse("").is_empty());
        assert!(PlainTextDictionary::parse("\n\n").is_empty());
    }
}
