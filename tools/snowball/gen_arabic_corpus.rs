//! Builds a synthetic Arabic corpus from the string literals inside Lucene's
//! generated `ArabicStemmer.java`, so the port can be differentially diffed
//! against the Java oracle: `snowball-data` publishes no Arabic vocabulary.
//!
//! Usage: gen_arabic_corpus <ArabicStemmer.java> <output.txt>

use std::collections::BTreeSet;
use std::fs;
use std::process::exit;

fn decode(raw: &str) -> String {
    let mut out = String::new();
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('u') => {
                let hex: String = (0..4).filter_map(|_| it.next()).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(ch) => out.push(ch),
                    None => exit(1),
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// Every `"..."` literal that appears in the file.
fn literals(src: &str) -> Vec<String> {
    let cs: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] != '"' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        let mut raw = String::new();
        while j < cs.len() {
            if cs[j] == '\\' && j + 1 < cs.len() {
                raw.push(cs[j]);
                raw.push(cs[j + 1]);
                j += 2;
                continue;
            }
            if cs[j] == '"' {
                break;
            }
            raw.push(cs[j]);
            j += 1;
        }
        out.push(decode(&raw));
        i = j + 1;
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: gen_arabic_corpus <ArabicStemmer.java> <output.txt>");
        exit(2);
    }
    let src = fs::read_to_string(&args[1]).expect("read java");
    let lits: Vec<String> = literals(&src)
        .into_iter()
        .filter(|s| !s.is_empty() && s.chars().any(|c| (c as u32) > 0x7F))
        .collect();

    // Letters of the Arabic block, plus a couple of non-Arabic code points to
    // push the grouping scans outside their ranges.
    let mut letters: Vec<char> = (0x0621..=0x064Au32).filter_map(char::from_u32).collect();
    letters.extend([
        '\u{0640}', '\u{0651}', '\u{0652}', '\u{0670}', '\u{0671}', 'a', 'A', '\u{00E4}',
    ]);

    let mut corpus: BTreeSet<String> = BTreeSet::new();
    for l in &lits {
        corpus.insert(l.clone());
        for c in &letters {
            corpus.insert(format!("{c}{l}"));
            corpus.insert(format!("{l}{c}"));
        }
    }
    // Two-literal concatenations: the stemmer's rules are multi-suffix driven.
    let head: Vec<&String> = lits.iter().take(40).collect();
    for a in &head {
        for l in &lits {
            corpus.insert(format!("{a}{l}"));
            corpus.insert(format!("{l}{a}"));
        }
    }
    // The definite article and the common verb/participle prefixes.
    for l in &lits {
        for p in ["ال", "وال", "بال", "فال", "كال", "ت", "ي", "ن", "م", "است"]
        {
            corpus.insert(format!("{p}{l}"));
        }
    }

    let mut out = String::new();
    for w in &corpus {
        out.push_str(w);
        out.push('\n');
    }
    fs::write(&args[2], out).expect("write corpus");
    eprintln!(
        "gen_arabic_corpus: {} literals -> {} words",
        lits.len(),
        corpus.len()
    );
}
