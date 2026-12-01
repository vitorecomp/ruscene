//! Diffs ruscene's Beider–Morse port against Apache Commons Codec's.
//!
//! Run with `--generate` to print the shared script of cases, or pass a script
//! path to replay it. The Java oracle reads the same script, so diffing the two
//! outputs checks the port.

use std::fmt::Write as _;
use std::io::{self, Read, Write};

use ruscene::analysis::phonetic::bm::{Lang, LanguageSet, NameType, PhoneticEngine, RuleType};
use ruscene::error::{Error, Result};

/// The words every configuration is run over.
const WORDS: &[&str] = &[
    "Renault",
    "Ortley",
    "d'ortley",
    "d'Angelo",
    "O'Neill",
    "MacDonald",
    "Mac",
    "Mc Donald",
    "de la Fontaine",
    "de Fontaine",
    "van der Berg",
    "van Gogh",
    "ben Gurion",
    "Smith",
    "Smyth",
    "Schmidt",
    "González",
    "Muller",
    "Müller",
    "Müller-Lüdenscheidt",
    "Smith-Jones",
    "Jean-Luc",
    "Straße",
    "Führer",
    "Aber",
    "Auerbach",
    "Ohrenbach",
    "Lipshitz",
    "Lippszyc",
    "Lewinsky",
    "Levinski",
    "Szczebrzeszyn",
    "Moskowitz",
    "Moscowitz",
    "Wojciechowski",
    "Zlotnik",
    "Nowak",
    "Kowalski",
    "Pszczyna",
    "Ivanov",
    "Petrov",
    "Иванов",
    "κύκλος",
    "魏",
    "이순신",
    "a",
    "ß",
    "tz",
    "h",
    "gh",
    "th",
    "augh",
    "",
];

/// The configuration names, matching the Java oracle.
const ENCODERS: &[&str] = &[
    "AshApprox",
    "AshExact",
    "GenApprox",
    "GenExact",
    "SepApprox",
    "SepExact",
    "GenApproxFirst",
    "GenApproxSmall",
    "GuessLangAsh",
    "GuessLangGen",
    "GuessLangSep",
    "GuessLangsGen",
];

/// Encodes `word` with the named configuration.
fn encode(name: &str, word: &str) -> Result<String> {
    match name {
        "GuessLangAsh" => return Ok(Lang::instance(NameType::Ashkenazi).guess_language(word)),
        "GuessLangGen" => return Ok(Lang::instance(NameType::Generic).guess_language(word)),
        "GuessLangSep" => return Ok(Lang::instance(NameType::Sephardic).guess_language(word)),
        "GuessLangsGen" => {
            return Ok(sorted(
                &Lang::instance(NameType::Generic).guess_languages(word),
            ));
        }
        _ => {}
    }

    let (name_type, rule_type) = match name {
        "AshApprox" | "AshExact" => (
            NameType::Ashkenazi,
            if name == "AshApprox" {
                RuleType::Approx
            } else {
                RuleType::Exact
            },
        ),
        "GenApprox" | "GenExact" | "GenApproxFirst" | "GenApproxSmall" => (
            NameType::Generic,
            if name == "GenApprox" || name == "GenApproxFirst" || name == "GenApproxSmall" {
                RuleType::Approx
            } else {
                RuleType::Exact
            },
        ),
        "SepApprox" | "SepExact" => (
            NameType::Sephardic,
            if name == "SepApprox" {
                RuleType::Approx
            } else {
                RuleType::Exact
            },
        ),
        _ => return Err(Error::Other(format!("unknown encoder {name}"))),
    };

    let concat = name != "GenApproxFirst";
    let max_phonemes = if name == "GenApproxSmall" { 2 } else { 20 };
    PhoneticEngine::with_max_phonemes(name_type, rule_type, concat, max_phonemes)?.encode(word)
}

/// Renders a language set with a stable order, Java's `TreeSet`.
fn sorted(languages: &LanguageSet) -> String {
    match languages {
        LanguageSet::Some(set) => {
            let mut out = String::from("[");
            for (index, language) in set.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                let _ = write!(out, "{language}");
            }
            out.push(']');
            out
        }
        LanguageSet::None => "NO_LANGUAGES".to_string(),
        LanguageSet::Any => "ANY_LANGUAGE".to_string(),
    }
}

fn main() -> Result<()> {
    let first = std::env::args().nth(1);
    let mut stdout = io::stdout();
    if first.as_deref() == Some("--generate") {
        for name in ENCODERS {
            for word in WORDS {
                writeln!(stdout, "{}\t{}", name, word)
                    .map_err(|error| Error::Other(format!("{error}")))?;
            }
        }
        return Ok(());
    }

    let mut input = String::new();
    match first {
        Some(path) => {
            let file = std::fs::File::open(&path)
                .map_err(|error| Error::Other(format!("failed to open {path}: {error}")))?;
            io::BufReader::new(file)
                .read_to_string(&mut input)
                .map_err(|error| Error::Other(format!("{error}")))?;
        }
        None => {
            io::stdin()
                .read_to_string(&mut input)
                .map_err(|error| Error::Other(format!("{error}")))?;
        }
    }

    for line in input.lines() {
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, '\t');
        let name = parts.next().unwrap_or_default();
        let word = parts.next().unwrap_or_default();
        let code = encode(name, word).unwrap_or_else(|_| "<error>".to_string());
        writeln!(stdout, "{}\t{} => {}", name, word, code)
            .map_err(|error| Error::Other(format!("{error}")))?;
    }
    Ok(())
}
