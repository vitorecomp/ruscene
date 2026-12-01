//! Diffs ruscene's `SpellChecker` against Lucene's own implementation.
//!
//! Run with `--generate` to print the shared script of cases, or pass a script
//! path (or pipe it in) to replay it and print what this port suggests. The Java
//! oracle reads the same script, so diffing the two outputs checks the port.

use std::io::{self, Read, Write};

use ruscene::error::Result;
use ruscene::index::{IndexWriterConfig, OpenMode};
use ruscene::search::spell::{PlainTextDictionary, SpellChecker, SuggestMode};
use ruscene::store::RamDirectory;

/// One oracle case: a dictionary, a query word, and the suggestion parameters.
struct Case {
    accuracy: f32,
    num_sug: usize,
    word: &'static str,
    words: &'static [&'static str],
}

/// The fixed case list, covering several word lengths and accuracies.
const CASES: &[Case] = &[
    Case {
        accuracy: 0.5,
        num_sug: 3,
        word: "spel",
        words: &[
            "fine", "good", "nice", "book", "books", "look", "spelling", "spell", "helping",
            "helpful",
        ],
    },
    Case {
        accuracy: 0.5,
        num_sug: 5,
        word: "spel",
        words: &[
            "fine", "good", "nice", "book", "books", "look", "spelling", "spell", "helping",
            "helpful",
        ],
    },
    Case {
        accuracy: 0.5,
        num_sug: 2,
        word: "bokk",
        words: &["book", "books", "look", "cook", "nook", "brook"],
    },
    Case {
        accuracy: 0.5,
        num_sug: 2,
        word: "goud",
        words: &["good", "gold", "god", "food", "mood", "goods"],
    },
    Case {
        accuracy: 0.8,
        num_sug: 3,
        word: "helppful",
        words: &[
            "helpful",
            "helpfully",
            "helpless",
            "help",
            "hopeful",
            "healthful",
        ],
    },
    Case {
        accuracy: 0.3,
        num_sug: 4,
        word: "helppful",
        words: &[
            "helpful",
            "helpfully",
            "helpless",
            "help",
            "hopeful",
            "healthful",
        ],
    },
    Case {
        accuracy: 0.5,
        num_sug: 1,
        word: "spell",
        words: &["spell", "spelling", "spells", "spelt", "spill"],
    },
    Case {
        accuracy: 0.5,
        num_sug: 3,
        word: "ab",
        words: &["ab", "abc", "abcd", "abdomen", "about"],
    },
    Case {
        accuracy: 0.5,
        num_sug: 3,
        word: "apple",
        words: &["apple", "apples", "apply", "ample", "maple", "ape"],
    },
    Case {
        accuracy: 0.5,
        num_sug: 3,
        word: "abcdefgh",
        words: &["abcdefgh", "abcdefghi", "abcdef", "abzdefgh", "abcdefgz"],
    },
    Case {
        accuracy: 0.5,
        num_sug: 5,
        word: "cat",
        words: &["bat", "hat", "rat", "cat", "cot", "cut", "scat", "cart"],
    },
    Case {
        accuracy: 0.9,
        num_sug: 3,
        word: "four",
        words: &["four", "for", "fourth", "pour", "your", "fours"],
    },
];

/// Prints the shared script: one case per line.
fn generate<W: Write>(out: &mut W) -> io::Result<()> {
    for case in CASES {
        writeln!(
            out,
            "{} {} {}\t{}",
            case.accuracy,
            case.num_sug,
            case.word,
            case.words.join(" ")
        )?;
    }
    Ok(())
}

/// Builds a checker over a fresh directory, indexes `words`, and suggests.
fn suggest(word: &str, words: &[&str], num_sug: usize, accuracy: f32) -> Result<Vec<String>> {
    let directory = RamDirectory::new();
    let mut checker = SpellChecker::new(Box::new(directory))?;
    let dictionary = PlainTextDictionary::parse(&words.join("\n"));
    let config = IndexWriterConfig::default().with_open_mode(OpenMode::Create);
    checker.index_dictionary(&dictionary, config, true)?;
    checker.suggest_similar_in(word, num_sug, None, SuggestMode::Always, accuracy)
}

/// Replays a script, printing `word => suggestions` per case.
fn replay<R: Read, W: Write>(input: &mut R, out: &mut W) -> Result<()> {
    let mut text = String::new();
    input
        .read_to_string(&mut text)
        .map_err(|error| ruscene::error::Error::Other(format!("read failed: {error}")))?;

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut halves = line.splitn(2, '\t');
        let head = halves.next().unwrap_or_default();
        let words: Vec<&str> = halves
            .next()
            .unwrap_or_default()
            .split(' ')
            .filter(|word| !word.is_empty())
            .collect();
        let mut fields = head.split(' ');
        let accuracy: f32 = fields.next().unwrap_or("0.5").parse().unwrap_or(0.5);
        let num_sug: usize = fields.next().unwrap_or("3").parse().unwrap_or(3);
        let word = fields.next().unwrap_or_default();

        let suggestions = suggest(word, &words, num_sug, accuracy)?;
        writeln!(out, "{} => {}", word, suggestions.join(","))
            .map_err(|error| ruscene::error::Error::Other(format!("write failed: {error}")))?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let first = std::env::args().nth(1);
    let mut stdout = io::stdout();
    if first.as_deref() == Some("--generate") {
        generate(&mut stdout)
            .map_err(|error| ruscene::error::Error::Other(format!("generate failed: {error}")))?;
        return Ok(());
    }
    match first {
        Some(path) => {
            let file = std::fs::File::open(&path).map_err(|error| {
                ruscene::error::Error::Other(format!("failed to open {path}: {error}"))
            })?;
            let mut reader = io::BufReader::new(file);
            replay(&mut reader, &mut stdout)
        }
        None => {
            let mut stdin = io::stdin();
            replay(&mut stdin, &mut stdout)
        }
    }
}
