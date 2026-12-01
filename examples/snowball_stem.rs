//! Stems every line of a file with one of the Snowball-generated stemmers in
//! [`ruscene::analysis::snowball_gen`], writing the stems to stdout.
//!
//! `cargo run --example snowball_stem -- <language> <input-file>`
//!
//! This exists to diff the port against an oracle: Lucene's own
//! `org.tartarus.snowball.ext.*` classes run on a JVM over the same input
//! produce the reference stream, and any difference is a porting bug rather
//! than a difference between Snowball versions.

use ruscene::analysis::snowball_gen as sg;

fn stem_fn(language: &str) -> fn(&str) -> String {
    match language {
        "arabic" => sg::arabic::ArabicStemmer::stem_str,
        "armenian" => sg::armenian::ArmenianStemmer::stem_str,
        "basque" => sg::basque::BasqueStemmer::stem_str,
        "catalan" => sg::catalan::CatalanStemmer::stem_str,
        "danish" => sg::danish::DanishStemmer::stem_str,
        "dutch" => sg::dutch::DutchStemmer::stem_str,
        "esperanto" => sg::esperanto::EsperantoStemmer::stem_str,
        "estonian" => sg::estonian::EstonianStemmer::stem_str,
        "finnish" => sg::finnish::FinnishStemmer::stem_str,
        "french" => sg::french::FrenchStemmer::stem_str,
        "german" => sg::german::GermanStemmer::stem_str,
        "greek" => sg::greek_snowball::GreekStemmer::stem_str,
        "hindi" => sg::hindi::HindiStemmer::stem_str,
        "hungarian" => sg::hungarian::HungarianStemmer::stem_str,
        "indonesian" => sg::indonesian::IndonesianStemmer::stem_str,
        "irish" => sg::irish::IrishStemmer::stem_str,
        "italian" => sg::italian::ItalianStemmer::stem_str,
        "lithuanian" => sg::lithuanian::LithuanianStemmer::stem_str,
        "nepali" => sg::nepali::NepaliStemmer::stem_str,
        "norwegian" => sg::norwegian::NorwegianStemmer::stem_str,
        "portuguese" => sg::portuguese_snowball::PortugueseStemmer::stem_str,
        "romanian" => sg::romanian::RomanianStemmer::stem_str,
        "russian" => sg::russian::RussianStemmer::stem_str,
        "serbian" => sg::serbian_snowball::SerbianStemmer::stem_str,
        "spanish" => sg::spanish::SpanishStemmer::stem_str,
        "swedish" => sg::swedish::SwedishStemmer::stem_str,
        "tamil" => sg::tamil::TamilStemmer::stem_str,
        "turkish" => sg::turkish::TurkishStemmer::stem_str,
        "yiddish" => sg::yiddish::YiddishStemmer::stem_str,
        other => {
            eprintln!("unknown language: {other}");
            std::process::exit(2);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: snowball_stem <language> <input-file>");
        std::process::exit(2);
    }
    let stem = stem_fn(&args[1]);
    let input = std::fs::read_to_string(&args[2]).expect("read input");
    let mut out = String::new();
    for line in input.lines() {
        out.push_str(&stem(line));
        out.push('\n');
    }
    print!("{out}");
}
