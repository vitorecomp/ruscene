//! Diffs ruscene's phonetic encoders against Apache Commons Codec's.
//!
//! Run with `--generate` to print the shared script of cases, or pass a script
//! path to replay it. The Java oracle reads the same script, so diffing the two
//! outputs checks the port.

use std::io::{self, Read, Write};

use ruscene::analysis::phonetic::{
    Caverphone2, ColognePhonetic, DaitchMokotoffSoundex, DoubleMetaphone, Encoder, Metaphone,
    Nysiis, RefinedSoundex, Soundex,
};
use ruscene::error::{Error, Result};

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
    "MacDonald",
    "Mac",
    "MacKnight",
    "K",
    "PH",
    "PF",
    "SCH",
    "Schmidt",
    "EE",
    "IE",
    "DT",
    "RT",
    "RD",
    "NT",
    "ND",
    "Stevenson",
    "Peter",
    "Lee",
    "Thompson",
    "Trough",
    "Cough",
    "Rough",
    "Tough",
    "Enough",
    "Gnome",
    "Lamb",
    "Wright",
    "Xavier",
    "Quentin",
    "Celtic",
    "Cincinnati",
    "Chicago",
    "Zebra",
    "Jazz",
    "Wikipedia",
    "Müller-Lüdenscheidt",
    "Straße",
    "Muller",
    "Schmidt",
    "Aachen",
    "Breschnew",
    "Meier",
    "Meyer",
    "Göring",
    "Goering",
    "Phone",
    "Smyth",
    "Consciousness",
    "Psychology",
    "Chair",
    "Character",
    "AUERBACH",
    "OHRBACH",
    "LIPSHITZ",
    "LIPPSZYC",
    "LEWINSKY",
    "LEVINSKI",
    "SZCZEBRZESZYN",
    "MOSKOWITZ",
    "MOSCOWITZ",
    "Wojciechowski",
    "Zlotnik",
    "Nowak",
    "Kowalski",
    "Pszczyna",
    "Führer",
    "Straße",
    "Müller",
    "Ivanov",
    "Petrov",
    "魏",
    "rybak",
    "rybakov",
];

/// The encoder names, matching the Java oracle.
const ENCODERS: &[&str] = &[
    "Soundex",
    "SoundexSimplified",
    "SoundexGenealogy",
    "RefinedSoundex",
    "Caverphone2",
    "ColognePhonetic",
    "Nysiis",
    "NysiisLoose",
    "Metaphone",
    "Metaphone8",
    "DoubleMetaphone",
    "DoubleMetaphoneAlt",
    "DaitchMokotoff",
    "DaitchMokotoffSoundex",
    "DaitchMokotoffNoFolding",
];

/// Encodes `word` with the named encoder, or `<error>` when the encoder
/// rejects it (Soundex does for a letter its table cannot map).
fn encode(name: &str, word: &str) -> String {
    let result = match name {
        "Soundex" => Soundex::us_english().encode(word),
        "SoundexSimplified" => Soundex::us_english_simplified().encode(word),
        "SoundexGenealogy" => Soundex::us_english_genealogy().encode(word),
        "RefinedSoundex" => RefinedSoundex::us_english().encode(word),
        "Caverphone2" => Ok(Caverphone2::new().encode(word)),
        "ColognePhonetic" => Ok(ColognePhonetic::new().cologne_phonetic(word)),
        "Nysiis" => Ok(Nysiis::new().nysiis(word)),
        "NysiisLoose" => Ok(Nysiis::with_strict(false).nysiis(word)),
        "Metaphone" => Ok(Metaphone::new().metaphone(word)),
        "Metaphone8" => Ok(Metaphone::with_max_code_len(8).metaphone(word)),
        "DoubleMetaphone" => Ok(DoubleMetaphone::new()
            .double_metaphone(word)
            .unwrap_or_else(|| "null".to_string())),
        "DoubleMetaphoneAlt" => Ok(DoubleMetaphone::new()
            .double_metaphone_with(word, true)
            .unwrap_or_else(|| "null".to_string())),
        "DaitchMokotoff" => Ok(DaitchMokotoffSoundex::new().encode(word)),
        "DaitchMokotoffSoundex" => Ok(DaitchMokotoffSoundex::new().soundex(word)),
        "DaitchMokotoffNoFolding" => Ok(DaitchMokotoffSoundex::with_folding(false).soundex(word)),
        other => Err(Error::Other(format!("unknown encoder {other}"))),
    };
    result.unwrap_or_else(|_| "<error>".to_string())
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
        let code = encode(name, word);
        writeln!(stdout, "{}\t{} => {}", name, word, code)
            .map_err(|error| Error::Other(format!("{error}")))?;
    }
    Ok(())
}
