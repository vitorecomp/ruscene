//! Diffs `AnalyzingSuggester` against Lucene's own implementation.
//!
//! `cargo run --example analyzing_oracle -- --generate` prints a deterministic
//! script of suggester cases; `cargo run --example analyzing_oracle -- <file>`
//! replays a script and prints, for each case, the suggestion count and the
//! suggestions as `weight:key` pairs.
//!
//! A case is a tab-separated header, an entry count, that many entries, and one
//! query:
//!
//! ```text
//! options \t maxSurfaceForms \t maxGraphExpansions \t preservePosInc \t analyzer \t num
//!   \t kind \t maxEdits \t transpositions \t nonFuzzyPrefix \t minFuzzyLength \t unicodeAware
//! entryCount
//! term \t weight            (entryCount times)
//! query
//! ```
//!
//! `analyzer` is `simple` or `stop`, and an empty query is written `@EMPTY@`.
//! `kind` is `analyzing` for an `AnalyzingSuggester` or `fuzzy` for a
//! `FuzzySuggester`, in which case the remaining fields carry its parameters.
//! The output is one line per case, `count \t weight:key|weight:key|...`, or
//! `count \t ERR` when the build or lookup failed.
//! `tools/analyzing/java_oracle.sh` runs this and Lucene's `Oracle` over the
//! same script and diffs the two.

use std::env;
use std::fs;
use std::io::{self, Write};

use ruscene::analysis::{Analyzer, SimpleAnalyzer, StopAnalyzer, TokenStreamToAutomaton};
use ruscene::suggest::analyzing::{
    DEFAULT_MAX_EDITS, DEFAULT_MIN_FUZZY_LENGTH, DEFAULT_NON_FUZZY_PREFIX, DEFAULT_TRANSPOSITIONS,
    DEFAULT_UNICODE_AWARE, FuzzySuggester,
};
use ruscene::suggest::{
    AnalyzingSuggester, EXACT_FIRST, InputEntry, Lookup, PRESERVE_SEP, replace_sep,
};
use ruscene::util::automaton::operations::determinize;
use ruscene::util::automaton::{MAX_DETERMINIZED_STATES, Utf32ToUtf8, get_finite_strings_limited};

/// One case: the suggester's options and its dictionary, then a query.
struct Case {
    options: u32,
    max_surface_forms: usize,
    max_graph_expansions: i32,
    preserve_position_increments: bool,
    stop_analyzer: bool,
    entries: Vec<(String, i64)>,
    query: String,
    num: usize,
    /// The fuzzy lookup parameters, when the case builds a `FuzzySuggester`.
    fuzzy: Option<FuzzyParams>,
}

/// The fuzzy lookup parameters a `FuzzySuggester` case overrides.
#[derive(Clone, Copy)]
struct FuzzyParams {
    max_edits: u8,
    transpositions: bool,
    non_fuzzy_prefix: usize,
    min_fuzzy_length: usize,
    unicode_aware: bool,
}

impl Default for FuzzyParams {
    fn default() -> Self {
        FuzzyParams {
            max_edits: DEFAULT_MAX_EDITS,
            transpositions: DEFAULT_TRANSPOSITIONS,
            non_fuzzy_prefix: DEFAULT_NON_FUZZY_PREFIX,
            min_fuzzy_length: DEFAULT_MIN_FUZZY_LENGTH,
            unicode_aware: DEFAULT_UNICODE_AWARE,
        }
    }
}

/// A tiny linear congruential generator, so a sweep is reproducible without a
/// dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn pick<'a>(&mut self, options: &[&'a str]) -> &'a str {
        options[self.below(options.len() as u64) as usize]
    }
}

/// The words a generated surface form is built from.
const WORDS: [&str; 12] = [
    "ghost",
    "apple",
    "wifi",
    "the",
    "of",
    "town",
    "Christmas",
    "router",
    "pie",
    "and",
    "Wi-Fi",
    "Zebra",
];

/// The hand-picked cases, which pin down the shapes the random sweep would only
/// hit by chance.
fn fixed_cases() -> Vec<Case> {
    let simple = |num, options, entries: Vec<(&str, i64)>, query: &str| Case {
        options,
        max_surface_forms: 256,
        max_graph_expansions: -1,
        preserve_position_increments: false,
        stop_analyzer: false,
        entries: entries
            .into_iter()
            .map(|(term, weight)| (term.to_string(), weight))
            .collect(),
        query: query.to_string(),
        num,
        fuzzy: None,
    };

    vec![
        // A plain prefix query.
        simple(
            10,
            EXACT_FIRST | PRESERVE_SEP,
            vec![("Hello World", 10), ("Hello There", 8), ("Help", 5)],
            "hel",
        ),
        // Punctuation folds away on both sides.
        simple(10, EXACT_FIRST, vec![("Wi-Fi Router", 10)], "wifi route"),
        // Only the leading token can match.
        simple(10, EXACT_FIRST, vec![("hello world", 10)], "world"),
        // An exact match promoted ahead of a heavier completion.
        simple(
            10,
            EXACT_FIRST,
            vec![("apple", 1), ("apple pie", 100)],
            "apple",
        ),
        // The same dictionary without the flag: weight decides.
        simple(10, 0, vec![("apple", 1), ("apple pie", 100)], "apple"),
        // A trailing separator, preserved.
        simple(
            10,
            EXACT_FIRST | PRESERVE_SEP,
            vec![("ghost", 5), ("ghost town", 3)],
            "ghost ",
        ),
        // The same with the separator dropped.
        simple(
            10,
            EXACT_FIRST,
            vec![("ghost", 5), ("ghost town", 3)],
            "ghost ",
        ),
        // Two surface forms of one analyzed form.
        simple(10, EXACT_FIRST, vec![("WiFi", 9), ("Wifi", 7)], "wi"),
        // A repeated surface form collapses to the heaviest.
        simple(10, EXACT_FIRST, vec![("wifi", 1), ("wifi", 9)], "wifi"),
        // An empty dictionary.
        simple(10, EXACT_FIRST, Vec::new(), "a"),
        // A query that matches nothing.
        simple(10, EXACT_FIRST, vec![("alpha", 1)], "zeta"),
        // Equal weights: the key breaks the tie.
        simple(
            10,
            EXACT_FIRST,
            vec![("alpha", 7), ("alto", 7), ("always", 7)],
            "al",
        ),
    ]
}

/// Cases pinning down the trailing-hole interaction between a
/// token-dropping filter and a query that ends on a separator.
fn trailing_hole_cases() -> Vec<Case> {
    let case = |analyzer_stop: bool,
                options: u32,
                preserve: bool,
                entries: Vec<(&str, i64)>,
                query: &str| Case {
        options,
        max_surface_forms: 256,
        max_graph_expansions: -1,
        preserve_position_increments: preserve,
        stop_analyzer: analyzer_stop,
        entries: entries
            .into_iter()
            .map(|(term, weight)| (term.to_string(), weight))
            .collect(),
        query: query.to_string(),
        num: 10,
        fuzzy: None,
    };

    let mut cases = Vec::new();
    for preserve in [false, true] {
        for (entry, queries) in [
            ("router-and", ["router", "router-"]),
            ("apple of", ["apple", "apple "]),
            ("apple of pie", ["apple", "apple "]),
            ("router ", ["router", "router "]),
        ] {
            for query in queries {
                cases.push(case(true, PRESERVE_SEP, preserve, vec![(entry, 13)], query));
                cases.push(case(
                    false,
                    PRESERVE_SEP,
                    preserve,
                    vec![(entry, 13)],
                    query,
                ));
            }
        }
    }
    cases.push(case(true, 0, false, vec![("router-and", 9)], "router-"));
    cases.push(case(true, 0, false, vec![("router-and", 9)], "router"));
    cases
}

/// The option combinations a generated case can use.
const OPTION_SETS: [u32; 4] = [0, EXACT_FIRST, PRESERVE_SEP, EXACT_FIRST | PRESERVE_SEP];

/// The hand-picked fuzzy cases: each edit kind, the transposition, the budget,
/// the fuzzy thresholds and the Unicode-aware alphabet, in the shapes that tell
/// them apart.
fn fuzzy_cases() -> Vec<Case> {
    let case = |params: FuzzyParams, entries: Vec<(&str, i64)>, query: &str| Case {
        options: EXACT_FIRST | PRESERVE_SEP,
        max_surface_forms: 256,
        max_graph_expansions: -1,
        preserve_position_increments: true,
        stop_analyzer: false,
        entries: entries
            .into_iter()
            .map(|(term, weight)| (term.to_string(), weight))
            .collect(),
        query: query.to_string(),
        num: 10,
        fuzzy: Some(params),
    };

    let defaults = FuzzyParams::default();
    let mut cases = vec![
        // A substitution, an insertion and a deletion each cost one edit.
        case(defaults, vec![("kitten", 10)], "kitteh"),
        case(defaults, vec![("kitten", 10)], "kittten"),
        case(defaults, vec![("kitten", 10)], "kittn"),
        // A transposition is one edit only when the flag says so: `kitetn`
        // swaps the two bytes after `kitt`, which classic Levenshtein charges
        // two edits for.
        case(defaults, vec![("kitten", 10)], "kitetn"),
        case(
            FuzzyParams {
                transpositions: false,
                ..defaults
            },
            vec![("kitten", 10)],
            "kitetn",
        ),
        // Two edits are one too many for the default budget, and just enough
        // for a raised one.
        case(defaults, vec![("kitten", 10)], "kxttxn"),
        case(
            FuzzyParams {
                max_edits: 2,
                ..defaults
            },
            vec![("kitten", 10)],
            "kxttxn",
        ),
        // A typo in the first byte, which the default prefix protects: opening
        // the prefix up reaches it, but only then.
        case(defaults, vec![("kitten", 10)], "sitten"),
        case(
            FuzzyParams {
                non_fuzzy_prefix: 0,
                ..defaults
            },
            vec![("kitten", 10)],
            "sitten",
        ),
        // Below the fuzzy threshold the query must match exactly, so a query
        // shorter than the word misses; lowering the threshold widens it.
        case(defaults, vec![("kitten", 10)], "ku"),
        case(
            FuzzyParams {
                min_fuzzy_length: 0,
                ..defaults
            },
            vec![("kitten", 10)],
            "ku",
        ),
        // Unicode-aware measures in code points: dropping `日` is one
        // code-point edit but three byte edits.
        case(
            FuzzyParams {
                max_edits: 2,
                ..defaults
            },
            vec![("日本語", 10)],
            "日",
        ),
        case(
            FuzzyParams {
                max_edits: 2,
                unicode_aware: true,
                ..defaults
            },
            vec![("日本語", 10)],
            "日",
        ),
        // The same drop measured on a query that is not a prefix of the word:
        // two code points sit below the default floor of three, so the floor
        // comes off and the alphabet is what tells the two cases apart.
        case(
            FuzzyParams {
                non_fuzzy_prefix: 0,
                min_fuzzy_length: 0,
                ..defaults
            },
            vec![("日本語", 10)],
            "本語",
        ),
        case(
            FuzzyParams {
                non_fuzzy_prefix: 0,
                min_fuzzy_length: 0,
                unicode_aware: true,
                ..defaults
            },
            vec![("日本語", 10)],
            "本語",
        ),
        // A Unicode-aware typo on a single code point.
        case(
            FuzzyParams {
                unicode_aware: true,
                ..defaults
            },
            vec![("café", 10)],
            "cafè",
        ),
        // Several completions under one accepted prefix, ranked by weight...
        case(defaults, vec![("kittea", 5), ("kitteb", 9)], "kitte"),
        // ...and the query's own surface form leading its longer completion.
        case(defaults, vec![("kitten", 5), ("kittens", 9)], "kitten"),
    ];
    // A stop-word analyzer, where the trailing-hole rule and the fuzzy ball
    // meet.
    let mut with_stop = case(
        defaults,
        vec![("the kitten", 10), ("the kitchen", 8)],
        "kittan",
    );
    with_stop.stop_analyzer = true;
    cases.push(with_stop);
    cases
}

/// The non-ASCII words the Unicode-aware sweep is built from.
const UNICODE_WORDS: [&str; 6] = ["café", "naïve", "日本語", "ру́сский", "Ελλάδα", "año"];

/// A reproducible sweep over the fuzzy options, dictionaries and query
/// mutations.
fn generated_fuzzy_cases() -> Vec<Case> {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    let mut cases = Vec::new();
    for _ in 0..1200 {
        let unicode_aware = rng.below(3) == 0;
        let words: &[&str] = if unicode_aware {
            &UNICODE_WORDS
        } else {
            &WORDS
        };
        let entry_count = rng.below(5);
        let mut entries = Vec::new();
        for _ in 0..entry_count {
            let word_count = 1 + rng.below(2);
            let mut term = String::new();
            for index in 0..word_count {
                if index > 0 {
                    term.push(' ');
                }
                term.push_str(rng.pick(words));
            }
            entries.push((term, 1 + rng.below(20) as i64));
        }

        let query = if entries.is_empty() || rng.below(5) == 0 {
            rng.pick(words).to_string()
        } else {
            let term = &entries[rng.below(entries.len() as u64) as usize].0;
            let edits = rng.below(4) as usize;
            mutate(&mut rng, term, edits)
        };

        cases.push(Case {
            options: OPTION_SETS[rng.below(4) as usize],
            max_surface_forms: *[1usize, 2, 256].get(rng.below(3) as usize).unwrap(),
            max_graph_expansions: *[-1i32, 3].get(rng.below(2) as usize).unwrap(),
            preserve_position_increments: rng.below(2) == 1,
            stop_analyzer: false,
            entries,
            query,
            num: 1 + rng.below(8) as usize,
            fuzzy: Some(FuzzyParams {
                max_edits: rng.below(3) as u8,
                transpositions: rng.below(2) == 1,
                non_fuzzy_prefix: rng.below(3) as usize,
                min_fuzzy_length: rng.below(4) as usize,
                unicode_aware,
            }),
        });
    }
    cases
}

/// Applies `count` random single-character edits to `text`.
fn mutate(rng: &mut Rng, text: &str, count: usize) -> String {
    // Characters rather than bytes, so the result stays valid UTF-8.
    let alphabet: Vec<char> = "abcdefghijklmnopqrstuvwxyz -".chars().collect();
    let mut chars: Vec<char> = text.chars().collect();
    for _ in 0..count {
        if chars.is_empty() {
            break;
        }
        match rng.below(4) {
            0 => {
                let at = rng.below(chars.len() as u64) as usize;
                chars[at] = alphabet[rng.below(alphabet.len() as u64) as usize];
            }
            1 => {
                let at = rng.below(chars.len() as u64 + 1) as usize;
                chars.insert(at, alphabet[rng.below(alphabet.len() as u64) as usize]);
            }
            2 => {
                let at = rng.below(chars.len() as u64) as usize;
                chars.remove(at);
            }
            _ => {
                if chars.len() >= 2 {
                    let at = rng.below(chars.len() as u64 - 1) as usize;
                    chars.swap(at, at + 1);
                }
            }
        }
    }
    chars.into_iter().collect()
}

/// A reproducible sweep over the options, dictionaries and query shapes.
fn generated_cases() -> Vec<Case> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut cases = Vec::new();
    for _ in 0..2400 {
        let entry_count = rng.below(5);
        let mut entries = Vec::new();
        for _ in 0..entry_count {
            let words = 1 + rng.below(3);
            let mut term = String::new();
            for word in 0..words {
                if word > 0 {
                    term.push(if rng.below(4) == 0 { '-' } else { ' ' });
                }
                term.push_str(rng.pick(&WORDS));
            }
            let weight = 1 + rng.below(20) as i64;
            entries.push((term, weight));
        }

        // The query is a random prefix of a dictionary term, the whole term, or
        // an unknown word, so it exercises exact, prefix and no-match lookups.
        let query = if entries.is_empty() || rng.below(4) == 0 {
            rng.pick(&WORDS).to_string()
        } else {
            let term = &entries[rng.below(entries.len() as u64) as usize].0;
            let cut = rng.below(term.len() as u64 + 1) as usize;
            // Cut at a character boundary so the query stays valid UTF-8.
            let cut = (0..=cut)
                .rev()
                .find(|&index| term.is_char_boundary(index))
                .unwrap_or(0);
            let mut query = term[..cut].to_string();
            if rng.below(6) == 0 {
                query.push(' ');
            }
            query
        };

        let max_surface_forms = *[1usize, 2, 4, 256].get(rng.below(4) as usize).unwrap();
        let max_graph_expansions = *[-1i32, 1, 3, 10].get(rng.below(4) as usize).unwrap();
        cases.push(Case {
            options: OPTION_SETS[rng.below(4) as usize],
            max_surface_forms,
            max_graph_expansions,
            preserve_position_increments: rng.below(2) == 1,
            stop_analyzer: rng.below(3) == 0,
            entries,
            query,
            num: 1 + rng.below(8) as usize,
            fuzzy: None,
        });
    }
    cases
}

fn print_script(cases: &[Case]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for case in cases {
        let fuzzy = case.fuzzy.unwrap_or_default();
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            case.options,
            case.max_surface_forms,
            case.max_graph_expansions,
            u8::from(case.preserve_position_increments),
            if case.stop_analyzer { "stop" } else { "simple" },
            case.num,
            if case.fuzzy.is_some() {
                "fuzzy"
            } else {
                "analyzing"
            },
            fuzzy.max_edits,
            u8::from(fuzzy.transpositions),
            fuzzy.non_fuzzy_prefix,
            fuzzy.min_fuzzy_length,
            u8::from(fuzzy.unicode_aware),
        )?;
        writeln!(out, "{}", case.entries.len())?;
        for (term, weight) in &case.entries {
            writeln!(out, "{term}\t{weight}")?;
        }
        writeln!(
            out,
            "{}",
            if case.query.is_empty() {
                "@EMPTY@"
            } else {
                &case.query
            }
        )?;
    }
    out.flush()
}

/// Parses a script into cases, skipping blank lines the way the Java oracle
/// does.
fn parse_script(text: &str) -> Result<Vec<Case>, String> {
    let mut lines = text.lines().filter(|line| !line.is_empty());
    let mut cases = Vec::new();
    while let Some(header) = lines.next() {
        let fields: Vec<&str> = header.split('\t').collect();
        if fields.len() != 12 {
            return Err(format!("malformed case header: {header:?}"));
        }
        let num = |index: usize| {
            fields[index]
                .parse::<usize>()
                .map_err(|_| header.to_string())
        };
        let entry_count: usize = lines
            .next()
            .ok_or("script ended inside a case")?
            .parse()
            .map_err(|_| header.to_string())?;
        let mut entries = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let line = lines.next().ok_or("script ended inside a case")?;
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 2 {
                return Err(format!("malformed entry line: {line:?}"));
            }
            entries.push((
                parts[0].to_string(),
                parts[1].parse().map_err(|_| line.to_string())?,
            ));
        }
        let query = lines
            .next()
            .ok_or("script ended inside a case")?
            .to_string();
        cases.push(Case {
            options: num(0)? as u32,
            max_surface_forms: num(1)?,
            max_graph_expansions: fields[2].parse().map_err(|_| header.to_string())?,
            preserve_position_increments: fields[3] == "1",
            stop_analyzer: fields[4] == "stop",
            entries,
            query: if query == "@EMPTY@" {
                String::new()
            } else {
                query
            },
            num: num(5)?,
            fuzzy: (fields[6] == "fuzzy").then(|| FuzzyParams {
                max_edits: fields[7].parse().unwrap_or(DEFAULT_MAX_EDITS),
                transpositions: fields[8] == "1",
                non_fuzzy_prefix: fields[9].parse().unwrap_or(DEFAULT_NON_FUZZY_PREFIX),
                min_fuzzy_length: fields[10].parse().unwrap_or(DEFAULT_MIN_FUZZY_LENGTH),
                unicode_aware: fields[11] == "1",
            }),
        });
    }
    Ok(cases)
}

/// Builds the suggester a case describes and renders its suggestions, as the
/// Java oracle does. A build or lookup failure renders as `ERR`.
fn run_case(case: &Case) -> String {
    let analyzer = || -> Box<dyn Analyzer> {
        if case.stop_analyzer {
            Box::new(StopAnalyzer::english())
        } else {
            Box::new(SimpleAnalyzer::new())
        }
    };
    let built = match case.fuzzy {
        Some(fuzzy) => FuzzySuggester::with_options(
            analyzer(),
            analyzer(),
            case.options,
            case.max_surface_forms,
            case.max_graph_expansions,
            case.preserve_position_increments,
            fuzzy.max_edits,
            fuzzy.transpositions,
            fuzzy.non_fuzzy_prefix,
            fuzzy.min_fuzzy_length,
            fuzzy.unicode_aware,
        )
        .map(Built::Fuzzy),
        None => AnalyzingSuggester::with_options(
            analyzer(),
            analyzer(),
            case.options,
            case.max_surface_forms,
            case.max_graph_expansions,
            case.preserve_position_increments,
        )
        .map(Built::Analyzing),
    };
    let mut suggester = match built {
        Ok(suggester) => suggester,
        Err(_) => return "ERR".to_string(),
    };
    let entries = case
        .entries
        .iter()
        .map(|(term, weight)| InputEntry::new(term.clone(), *weight));
    let count = match &mut suggester {
        Built::Analyzing(suggester) => {
            if suggester.build(entries).is_err() {
                return "ERR".to_string();
            }
            suggester.count()
        }
        Built::Fuzzy(suggester) => {
            if suggester.build(entries).is_err() {
                return "ERR".to_string();
            }
            suggester.count()
        }
    };

    let results = match &suggester {
        Built::Analyzing(suggester) => suggester.lookup(&case.query, case.num),
        Built::Fuzzy(suggester) => suggester.lookup(&case.query, case.num),
    };
    match results {
        Ok(results) => {
            let rendered = results
                .iter()
                .map(|result| format!("{}:{}", result.weight, result.key))
                .collect::<Vec<_>>()
                .join("|");
            format!("{count}\t{rendered}")
        }
        Err(_) => format!("{count}\tERR"),
    }
}

/// Either suggester a case can build.
enum Built {
    Analyzing(AnalyzingSuggester),
    Fuzzy(FuzzySuggester),
}

/// Builds the automaton a case's analyzer makes of `text`, after the separator
/// rewrite the suggester applies — the internals the lookup compares.
///
/// `convert` additionally applies the fuzzy suggester's automaton conversion,
/// which the index side does and the query side does not.
fn analyzed_forms(case: &Case, text: &str, convert: bool) -> Vec<String> {
    let analyzer: Box<dyn Analyzer> = if case.stop_analyzer {
        Box::new(StopAnalyzer::english())
    } else {
        Box::new(SimpleAnalyzer::new())
    };
    let (tokens, end_increment) = analyzer.analyze_with_end("", text);
    let mut builder = TokenStreamToAutomaton::new();
    builder.set_preserve_position_increments(case.preserve_position_increments);
    builder.set_final_offset_gap_as_hole(true);
    if case.fuzzy.is_some_and(|fuzzy| fuzzy.unicode_aware) {
        builder.set_unicode_arcs(true);
    }
    let automaton = builder.to_automaton_with_end(&tokens, text.len(), end_increment);
    let automaton = replace_sep(&automaton, case.options & PRESERVE_SEP != 0);
    // A fuzzy suggester converts the analyzed form on the way in, exactly as
    // its lookup hook does.
    let automaton = match case.fuzzy {
        Some(fuzzy) if fuzzy.unicode_aware && convert => determinize(
            &Utf32ToUtf8::new().convert(&automaton),
            MAX_DETERMINIZED_STATES,
        )
        .unwrap_or(automaton),
        _ => automaton,
    };
    let Ok(strings) = get_finite_strings_limited(&automaton, 1000) else {
        return vec!["ERR".to_string()];
    };
    let mut rendered: Vec<String> = strings
        .iter()
        .map(|labels| {
            labels
                .iter()
                .map(|label| label.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    rendered.sort();
    rendered
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--generate") => {
            print_script(&fixed_cases())?;
            print_script(&trailing_hole_cases())?;
            print_script(&fuzzy_cases())?;
            print_script(&generated_cases())?;
            print_script(&generated_fuzzy_cases())?;
        }
        Some("--case") => {
            // Prints the case at the given one-based index, in script form.
            let index: usize = args[1].parse()?;
            let mut cases = fixed_cases();
            cases.extend(trailing_hole_cases());
            cases.extend(fuzzy_cases());
            cases.extend(generated_cases());
            cases.extend(generated_fuzzy_cases());
            print_script(&cases[index - 1..index])?;
        }
        Some("--dump") => {
            // Prints the analyzed forms of each entry and of the query: the
            // internals the lookup compares, for diffing against Lucene.
            let text = fs::read_to_string(&args[1])?;
            let cases = parse_script(&text)?;
            let stdout = io::stdout();
            let mut out = io::BufWriter::new(stdout.lock());
            for case in &cases {
                writeln!(out, "{}", run_case(case))?;
                for (term, _) in &case.entries {
                    writeln!(
                        out,
                        "E:{term}={}",
                        analyzed_forms(case, term, true).join(";")
                    )?;
                }
                writeln!(
                    out,
                    "Q={}",
                    analyzed_forms(case, &case.query, false).join(";")
                )?;
            }
            out.flush()?;
        }
        Some(path) => {
            let text = fs::read_to_string(path)?;
            let cases = parse_script(&text)?;
            let stdout = io::stdout();
            let mut out = io::BufWriter::new(stdout.lock());
            for case in &cases {
                writeln!(out, "{}", run_case(case))?;
            }
            out.flush()?;
        }
        None => {
            eprintln!("usage: analyzing_oracle --generate | analyzing_oracle <script>");
            std::process::exit(2);
        }
    }
    Ok(())
}
