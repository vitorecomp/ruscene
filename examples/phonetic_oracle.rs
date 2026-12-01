//! Diffs ruscene's phonetic encoders against Apache Commons Codec's.
//!
//! Run with `--generate` to print the shared script of cases, or pass a script
//! path to replay it. The Java oracle reads the same script, so diffing the two
//! outputs checks the port.

use std::io::{self, Read, Write};

use ruscene::analysis::phonetic::{Encoder, RefinedSoundex, Soundex};
use ruscene::error::Result;

/// The words every encoder is run over.
const WORDS: &[&str] = &[
    "Robert",
    "Rupert",
    "Rubin",
    "Ashcraft",
    "Ashcroft",
    "Tymczak",
    "Pfister",
    "Honeyman",
    "Smith",
    "Braz",
    "Caren",
    "Hayers",
    "Lambard",
    "Wheat",
    "BHB",
    "BAB",
    "A",
    "R163",
    "  Ru-pert! ",
    "123",
    "Lloyd",
    "Jackson",
    "Gauss",
    "Ghosh",
    "Knuth",
    "Kant",
    "Wade",
    "Ladd",
    "Knight",
    "Night",
    "Brazz",
    "BB",
    "B",
    "",
];

/// The encoder names, matching the Java oracle.
const ENCODERS: &[&str] = &[
    "Soundex",
    "SoundexSimplified",
    "SoundexGenealogy",
    "RefinedSoundex",
];

/// Encodes `word` with the named encoder.
fn encode(name: &str, word: &str) -> Result<String> {
    match name {
        "Soundex" => Soundex::us_english().encode(word),
        "SoundexSimplified" => Soundex::us_english_simplified().encode(word),
        "SoundexGenealogy" => Soundex::us_english_genealogy().encode(word),
        "RefinedSoundex" => RefinedSoundex::us_english().encode(word),
        other => Err(ruscene::error::Error::Other(format!(
            "unknown encoder {other}"
        ))),
    }
}

fn main() -> Result<()> {
    let first = std::env::args().nth(1);
    let mut stdout = io::stdout();
    if first.as_deref() == Some("--generate") {
        for name in ENCODERS {
            for word in WORDS {
                writeln!(stdout, "{}\t{}", name, word)
                    .map_err(|error| ruscene::error::Error::Other(format!("{error}")))?;
            }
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
                .map_err(|error| ruscene::error::Error::Other(format!("{error}")))?;
        }
        None => {
            io::stdin()
                .read_to_string(&mut input)
                .map_err(|error| ruscene::error::Error::Other(format!("{error}")))?;
        }
    }

    for line in input.lines() {
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, '\t');
        let name = parts.next().unwrap_or_default();
        let word = parts.next().unwrap_or_default();
        let code = encode(name, word)?;
        writeln!(stdout, "{}\t{} => {}", name, word, code)
            .map_err(|error| ruscene::error::Error::Other(format!("{error}")))?;
    }
    Ok(())
}
