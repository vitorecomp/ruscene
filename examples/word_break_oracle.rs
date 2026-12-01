//! Diffs ruscene's `WordBreakSpellChecker` against Lucene's implementation.
//!
//! Run with `--generate` to print the shared script of cases, or pass a script
//! path to replay it. The Java oracle reads the same script, so diffing the two
//! outputs checks the port.

use std::fmt::Write as _;
use std::io::{self, Read, Write};

use ruscene::document::{Document, Field};
use ruscene::error::Result;
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::spell::{
    BreakSuggestionSortMethod, SEPARATOR_TERM, SuggestMode, WordBreakSpellChecker,
};
use ruscene::store::RamDirectory;

/// One oracle case.
struct Case {
    /// `B` for word breaks, `C` for word combinations.
    op: char,
    max_sug: usize,
    /// `W` when-not-in-index, `M` more-popular, `A` always.
    mode: char,
    /// `MAX` or `SUM` for word breaks.
    sort: &'static str,
    /// The term to break, or the space-separated terms to combine.
    payload: &'static str,
    /// Optional config as `minSuggFreq|minBreakLen|maxChanges|maxCombineLen|maxEvals`,
    /// with `-` keeping Lucene's default.
    config: &'static str,
    /// Space-separated `term:freq` entries.
    dict: &'static str,
}

/// The fixed case list.
const CASES: &[Case] = &[
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'A',
        sort: "MAX",
        payload: "sunflower",
        config: DEFAULT_CONFIG,
        dict: "sun:5 flower:4 sunflow:2 lower:1",
    },
    Case {
        op: 'B',
        max_sug: 3,
        mode: 'A',
        sort: "SUM",
        payload: "sunflower",
        config: DEFAULT_CONFIG,
        dict: "sun:5 flower:4 sunflow:2 lower:1",
    },
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'A',
        sort: "MAX",
        payload: "samsung",
        config: DEFAULT_CONFIG,
        dict: "sam:3 sung:2 samsung:7",
    },
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'W',
        sort: "MAX",
        payload: "sunflower",
        config: DEFAULT_CONFIG,
        dict: "sun:5 flower:4 sunflower:1",
    },
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'M',
        sort: "MAX",
        payload: "sunflower",
        config: DEFAULT_CONFIG,
        dict: "sun:5 flower:4",
    },
    Case {
        op: 'B',
        max_sug: 5,
        mode: 'A',
        sort: "MAX",
        payload: "abcdef",
        config: DEFAULT_CONFIG,
        dict: "ab:3 cd:3 ef:3 abc:2 bcde:2",
    },
    Case {
        op: 'B',
        max_sug: 5,
        mode: 'M',
        sort: "MAX",
        payload: "abcdef",
        config: DEFAULT_CONFIG,
        dict: "ab:3 cd:3 ef:3",
    },
    // A second break needs maxChanges 2.
    Case {
        op: 'B',
        max_sug: 5,
        mode: 'A',
        sort: "MAX",
        payload: "abcdef",
        config: "-|-|2|-|-",
        dict: "ab:3 cd:3 ef:3",
    },
    // The frequency floor and the ordering both matter here.
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'A',
        sort: "MAX",
        payload: "sunflower",
        config: DEFAULT_CONFIG,
        dict: "s:5 unflower:4 sun:2 flower:2",
    },
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'A',
        sort: "SUM",
        payload: "sunflower",
        config: DEFAULT_CONFIG,
        dict: "s:5 unflower:4 sun:2 flower:2",
    },
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'A',
        sort: "MAX",
        payload: "sunflower",
        config: "4|-|-|-|-",
        dict: "s:5 unflower:4 sun:2 flower:2",
    },
    // MAX and SUM disagree on which of these two two-word splits is better.
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'A',
        sort: "MAX",
        payload: "abcdef",
        config: DEFAULT_CONFIG,
        dict: "ab:10 cdef:1 abc:6 def:6",
    },
    Case {
        op: 'B',
        max_sug: 2,
        mode: 'A',
        sort: "SUM",
        payload: "abcdef",
        config: DEFAULT_CONFIG,
        dict: "ab:10 cdef:1 abc:6 def:6",
    },
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'A',
        sort: "MAX",
        payload: "sun flower",
        config: DEFAULT_CONFIG,
        dict: "sunflower:7 sun:5 flower:4",
    },
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'M',
        sort: "MAX",
        payload: "sun flower",
        config: DEFAULT_CONFIG,
        dict: "sunflower:7 sun:5 flower:4",
    },
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'M',
        sort: "MAX",
        payload: "sun flower",
        config: DEFAULT_CONFIG,
        dict: "sunflower:3 sun:5 flower:4",
    },
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'W',
        sort: "MAX",
        payload: "sun flower",
        config: DEFAULT_CONFIG,
        dict: "sunflower:7 sun:5 flower:4",
    },
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'W',
        sort: "MAX",
        payload: "sun flower",
        config: DEFAULT_CONFIG,
        dict: "sunflower:7 sun:5",
    },
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'A',
        sort: "MAX",
        payload: "sun ~ flower",
        config: DEFAULT_CONFIG,
        dict: "sunflower:7 sun:5 flower:4",
    },
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'A',
        sort: "MAX",
        payload: "a b c",
        config: DEFAULT_CONFIG,
        dict: "ab:3 abc:2",
    },
    // A combined word longer than maxCombineWordLength is not offered.
    Case {
        op: 'C',
        max_sug: 3,
        mode: 'A',
        sort: "MAX",
        payload: "sun flower",
        config: "-|-|-|4|-",
        dict: "sunflower:7 sun:5 flower:4",
    },
];

impl Case {
    /// The case's script line.
    fn script_line(&self) -> String {
        let params = if self.op == 'B' {
            format!("{} {} {}", self.max_sug, self.mode, self.sort)
        } else {
            format!("{} {}", self.max_sug, self.mode)
        };
        format!(
            "{}\t{}\t{}\t{}\t{}",
            self.op, params, self.payload, self.config, self.dict
        )
    }
}

/// The default config placeholder: every knob keeps Lucene's default.
const DEFAULT_CONFIG: &str = "-|-|-|-|-";

/// Applies an optional config string to `checker`.
fn apply_config(checker: &mut WordBreakSpellChecker, config: &str) {
    if config.is_empty() || config == DEFAULT_CONFIG {
        return;
    }
    let fields: Vec<&str> = config.split('|').collect();
    let number = |index: usize| -> Option<usize> {
        fields
            .get(index)
            .and_then(|field| field.parse::<usize>().ok())
    };
    if let Some(value) = number(0) {
        checker.set_min_suggestion_frequency(value as i32);
    }
    if let Some(value) = number(1) {
        checker.set_min_break_word_length(value);
    }
    if let Some(value) = number(2) {
        checker.set_max_changes(value);
    }
    if let Some(value) = number(3) {
        checker.set_max_combine_word_length(value);
    }
    if let Some(value) = number(4) {
        checker.set_max_evaluations(value);
    }
}

/// Parses the `mode` token.
fn mode_of(token: &str) -> SuggestMode {
    match token {
        "A" => SuggestMode::Always,
        "M" => SuggestMode::MorePopular,
        _ => SuggestMode::WhenNotInIndex,
    }
}

/// Parses the `sort` token.
fn sort_of(token: &str) -> BreakSuggestionSortMethod {
    match token {
        "SUM" => BreakSuggestionSortMethod::NumChangesThenSummedFrequency,
        _ => BreakSuggestionSortMethod::NumChangesThenMaxFrequency,
    }
}

/// Builds an index holding each `term:freq` in `dict` as `freq` documents.
fn build_reader(dict: &str) -> Result<IndexReader> {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for entry in dict.split(' ').filter(|entry| !entry.is_empty()) {
        let (term, freq) = entry.rsplit_once(':').unwrap_or((entry, "1"));
        let freq: usize = freq.parse().unwrap_or(1);
        for _ in 0..freq {
            let mut document = Document::new();
            document.add(Field::string("word", term));
            writer.add_document(document)?;
        }
    }
    writer.commit()?;
    writer.close()?;
    IndexReader::open(Box::new(directory))
}

/// Replays one script line and returns the output line.
fn replay_line(line: &str) -> Result<String> {
    let parts: Vec<&str> = line.split('\t').collect();
    let op = parts[0].trim();
    let params: Vec<&str> = parts
        .get(1)
        .copied()
        .unwrap_or("")
        .split(' ')
        .filter(|part| !part.is_empty())
        .collect();
    let payload = parts.get(2).copied().unwrap_or("");
    let config = parts.get(3).copied().unwrap_or("");
    let dict = parts.get(4).copied().unwrap_or("");

    let reader = build_reader(dict)?;
    let mut checker = WordBreakSpellChecker::new();
    apply_config(&mut checker, config);
    let mut output = String::new();

    if op == "B" {
        let max_sug: usize = params[0].parse().unwrap_or(1);
        let mode = mode_of(params.get(1).copied().unwrap_or("W"));
        let sort = sort_of(params.get(2).copied().unwrap_or("MAX"));
        let suggestions =
            checker.suggest_word_breaks(("word", payload), max_sug, &reader, mode, sort)?;
        let mut joined = String::new();
        for (index, words) in suggestions.iter().enumerate() {
            if index > 0 {
                joined.push('|');
            }
            for (word_index, word) in words.iter().enumerate() {
                if word_index > 0 {
                    joined.push(',');
                }
                let _ = write!(joined, "{}:{}", word.string, word.score as i64);
            }
        }
        let _ = write!(output, "B {} => {}", payload, joined);
    } else {
        let max_sug: usize = params[0].parse().unwrap_or(1);
        let mode = mode_of(params.get(1).copied().unwrap_or("W"));
        let terms: Vec<(&str, &str)> = payload
            .split(' ')
            .filter(|term| !term.is_empty())
            .map(|term| {
                if term == "~" {
                    SEPARATOR_TERM
                } else {
                    ("word", term)
                }
            })
            .collect();
        let suggestions = checker.suggest_word_combinations(&terms, max_sug, &reader, mode)?;
        let mut joined = String::new();
        for (index, combined) in suggestions.iter().enumerate() {
            if index > 0 {
                joined.push('|');
            }
            let word = &combined.suggestion;
            let _ = write!(joined, "{}:{}[", word.string, word.freq);
            for (position, term_index) in combined.original_term_indexes.iter().enumerate() {
                if position > 0 {
                    joined.push('+');
                }
                let _ = write!(joined, "{}", term_index);
            }
            joined.push(']');
        }
        let _ = write!(output, "C {} => {}", payload, joined);
    }
    Ok(output)
}

fn main() -> Result<()> {
    let first = std::env::args().nth(1);
    let mut stdout = io::stdout();
    if first.as_deref() == Some("--generate") {
        for case in CASES {
            writeln!(stdout, "{}", case.script_line())
                .map_err(|error| ruscene::error::Error::Other(format!("write failed: {error}")))?;
        }
        return Ok(());
    }

    let mut input = String::new();
    match first {
        Some(path) => {
            let file = std::fs::File::open(&path).map_err(|error| {
                ruscene::error::Error::Other(format!("failed to open {path}: {error}"))
            })?;
            io::BufReader::new(file)
                .read_to_string(&mut input)
                .map_err(|error| ruscene::error::Error::Other(format!("read failed: {error}")))?;
        }
        None => {
            io::stdin()
                .read_to_string(&mut input)
                .map_err(|error| ruscene::error::Error::Other(format!("read failed: {error}")))?;
        }
    }

    for line in input.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let output = replay_line(line)?;
        writeln!(stdout, "{}", output)
            .map_err(|error| ruscene::error::Error::Other(format!("write failed: {error}")))?;
    }
    Ok(())
}
