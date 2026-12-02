//! Indexing and search benchmarks.
//!
//! Run with `cargo bench`. A dependency-free harness (declared with
//! `harness = false` in `Cargo.toml`) so the crate stays free of a benchmark
//! framework: it builds a deterministic corpus, indexes it once, and then times
//! the read path, reporting throughput and mean latency.
//!
//! Set `RUSCENE_BENCH_DOCS` to change the corpus size (default 50,000) and
//! `RUSCENE_BENCH_QUERIES` to change the number of queries timed per search
//! (default 2,000).

use std::hint::black_box;
use std::time::{Duration, Instant};

use ruscene::Result;
use ruscene::document::{Document, Field};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{BooleanQuery, IndexSearcher, Occur, PhraseQuery, TermQuery};
use ruscene::store::RamDirectory;

/// A fixed vocabulary: the benchmark must be reproducible run to run.
const WORDS: [&str; 20] = [
    "the", "quick", "brown", "fox", "jumps", "over", "lazy", "dog", "river", "mountain", "forest",
    "valley", "silent", "bright", "shadow", "morning", "evening", "north", "south", "horizon",
];

/// A tiny deterministic LCG, so the corpus does not depend on `rand`.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        // Numerical Recipes' constants; the low bits are discarded by the shift.
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 16
    }

    fn pick(&mut self) -> &'static str {
        WORDS[(self.next() as usize) % WORDS.len()]
    }
}

/// Builds a corpus of `count` documents of `words` tokens each.
fn corpus(count: usize, words: usize) -> Vec<String> {
    let mut rng = Lcg(0x9E37_79B9_7F4A_7C15);
    (0..count)
        .map(|_| {
            let mut body = String::with_capacity(words * 8);
            for index in 0..words {
                if index > 0 {
                    body.push(' ');
                }
                body.push_str(rng.pick());
            }
            body
        })
        .collect()
}

/// Runs `iterations` of `f`, returning the total elapsed time.
fn timed(iterations: usize, mut f: impl FnMut()) -> Duration {
    let start = Instant::now();
    for _ in 0..iterations {
        f();
    }
    start.elapsed()
}

/// Prints a throughput line for `total` units over `elapsed`.
fn report(label: &str, total: usize, elapsed: Duration) {
    let seconds = elapsed.as_secs_f64();
    let per_second = if seconds > 0.0 {
        total as f64 / seconds
    } else {
        f64::INFINITY
    };
    let per_operation = elapsed / total.max(1) as u32;
    println!(
        "{label:<28} {total:>8} ops in {seconds:>7.3}s  = {per_second:>12.0} ops/s  ({per_operation:>10?}/op)"
    );
}

fn main() -> Result<()> {
    let docs: usize = std::env::var("RUSCENE_BENCH_DOCS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(50_000);
    let queries: usize = std::env::var("RUSCENE_BENCH_QUERIES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2_000);

    println!("ruscene benchmarks: {docs} documents, {queries} queries per search\n");

    let bodies = corpus(docs, 40);
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));

    // ---- Indexing ----
    let build_start = Instant::now();
    for (index, body) in bodies.iter().enumerate() {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::stored("title", format!("document {index}")));
        writer.add_document(document)?;
    }
    let add_time = build_start.elapsed();
    report("index: add_document", docs, add_time);

    let commit_start = Instant::now();
    writer.commit()?;
    writer.close()?;
    let commit_time = commit_start.elapsed();
    report("index: commit", docs, commit_time);

    // ---- Search ----
    let reader = IndexReader::open(Box::new(directory))?;
    println!(
        "\nindexed {} documents in {} segment(s)\n",
        reader.num_docs(),
        reader.num_segments()
    );
    let searcher = IndexSearcher::new(reader);

    let term = TermQuery::new("body", "fox");
    let hits = searcher.search(black_box(&term), 10)?;
    report(
        "search: term",
        queries,
        timed(queries, || {
            black_box(searcher.search(&term, 10).unwrap());
        }),
    );
    println!("  ({hits} raw hits)", hits = hits.total_hits);

    let phrase = PhraseQuery::new("body", vec!["quick".to_string(), "brown".to_string()]);
    report(
        "search: phrase",
        queries,
        timed(queries, || {
            black_box(searcher.search(&phrase, 10).unwrap());
        }),
    );

    let boolean = BooleanQuery::new()
        .with(Occur::Must, Box::new(TermQuery::new("body", "fox")))
        .with(Occur::MustNot, Box::new(TermQuery::new("body", "river")));
    report(
        "search: boolean",
        queries,
        timed(queries, || {
            black_box(searcher.search(&boolean, 10).unwrap());
        }),
    );

    Ok(())
}
