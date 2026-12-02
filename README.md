# ruscene

A Rust port of [Apache Lucene](https://lucene.apache.org/) 10.6.0: a search library that
reads and writes Lucene's index files. ruscene is the engine under
[rucene-search](https://github.com/vitorecomp/rucene-search), an OpenSearch-compatible
server.

**Status: in progress.** A broad library exists and its own tests pass. It cannot yet
exchange an index with Java Lucene, and no feature is verified against Java Lucene in the
sense of the specification. The section [Status](#status) has the measured facts.

## What it is

ruscene aims to be a **complete port**: every feature of Lucene exists and gives the same
results. It does not copy Lucene's classes. It keeps its own architecture and mirrors
Lucene's package layout, so that the Rust and Java sources can be read side by side.

The project has three aims:

- **Same behaviour.** For the same documents and the same request, ruscene returns what
  Java Lucene returns: the same documents in the same order, the same tokens, the same
  explanations.
- **Same files.** An index written by ruscene opens in Java Lucene, and the reverse. The
  two can share one index directory.
- **Same speed, half the memory.** On the same machine ruscene must reach at least 95% of
  Java Lucene's indexing and query throughput with at most half of its memory. An index
  larger than RAM must work.

## Status

This section is the only part of the README that changes with the code. Whoever closes a
work package updates it. Every number states how it was measured.

The following table describes revision `19d6366` of 2026-12-02.
[specs/03-baseline.md](specs/03-baseline.md) has the methods and the details.

| Item | State |
|---|---|
| Code | One crate with 266 source files and 169,613 lines of Rust, two dependencies, no `unsafe` |
| Tests | 1,658 pass and none fails (`cargo test --all-features`) |
| Features with a namesake in the code | 567 of 2,060, which is 28% (`specs/tools/lucene_ledger.py`). A namesake shows where work started. It is not evidence of behaviour. |
| Features verified against Java Lucene | 0 of 2,060. The oracle manifest that defines verification does not exist yet. |
| Index interchange with Java Lucene | Fails in both directions. The interchange probe passes 5 of 12 checks (`specs/tools/interop-probe/run.sh`). |
| Index on disk | A compound index written to `FsDirectory` does not open again. Other indices do. |
| Engine | Search is eager, a reader holds its segments in memory, and the writer serves one thread |
| File formats | Readers and writers for eleven formats of the default codec, with byte-level tests of their own |
| Oracles | 25 scripts under `tools/` compare an area with Lucene 10.6.0. They run by hand, not in CI. |
| Gates passed | None |
| Speed and memory against Java Lucene | Not measured. `cargo bench` runs the repository's own harness, without a Java baseline. |
| Open points awaiting the owner | 13, listed in the [decision log](specs/00-decisions.md#open-points) |

## Roadmap

The plan has no dates. Each milestone closes when its automated gate passes, and each
engine gate from GE1 on produces a tagged pre-release.

| Tag | Gate | What works |
|---|---|---|
| 0.2 | GE1 | Indices move between ruscene and Java Lucene in both directions |
| 0.3 | GE2 | Readers that open without loading segments, on indices larger than memory |
| 0.4 | GE3 | Streaming search with results equal to Java's and query speed at parity |
| 0.5 | GE4 | Concurrent indexing, near-real-time readers, durable commits |
| 0.6 | GE5 | Doc-values and points access for analytics |
| 0.7 | GE6 | Vector search with index-compatible HNSW |
| 0.8 | GE7 | Replication hooks |
| 1.0 | G-1.0 | The complete port: every lane closed and every feature verified |

Five lanes run beside the engine: analysis, the query modules, spatial, the other codecs,
and the tools. With the engine they cover the 34 Lucene modules that have a function
outside the Java build.

## How it is verified

- **Oracles.** For each feature, a Java program runs Lucene 10.6.0 and a Rust program
  runs ruscene on the same cases. Both print a trace, and the traces must be equal. The
  Java traces are checked in as fixtures, so `cargo test` needs no Java.
- **Interchange.** Java's `CheckIndex` must find no problem in an index that ruscene
  writes, and ruscene must open and search an index that Java writes.
- **Differential search.** Generated indices and requests run on both sides, and whole
  result lists are compared.
- **Gates.** Scale, speed, and memory are measured against Java Lucene under the same
  limits.

A feature counts as done only when an oracle covers it. A type that carries a Lucene name
does not count. The port is complete when every feature is verified or carries a
registered deviation, every gate passes, and rucene-search's engine contract passes.

## Build and test

```console
$ cargo build
$ cargo test
```

The CI workflow runs `cargo fmt --all --check`, Clippy with warnings as errors, and
`cargo test --all-features`.

The interchange probe needs a JDK of version 21 or newer:

```console
$ specs/tools/interop-probe/run.sh
```

Each oracle script under `tools/` states its usage in its header. The scripts expect a
JDK unpacked at `target/jdk-21.0.13.1+2` and `lucene-core-10.6.0.jar` under
`target/lucene-jar`.

## Example

The following program indexes two documents and runs a term query:

```rust
use ruscene::Result;
use ruscene::document::{Document, Field};
use ruscene::index::{IndexReader, IndexWriter, IndexWriterConfig};
use ruscene::search::{IndexSearcher, TermQuery};
use ruscene::store::RamDirectory;

fn main() -> Result<()> {
    let directory = RamDirectory::new();
    let mut writer = IndexWriter::new(IndexWriterConfig::default(), Box::new(directory.clone()));
    for (title, body) in [("First", "the quick brown fox"), ("Second", "the lazy dog")] {
        let mut document = Document::new();
        document.add(Field::text("body", body));
        document.add(Field::stored("title", title));
        writer.add_document(document)?;
    }
    writer.commit()?;
    writer.close()?;

    let searcher = IndexSearcher::new(IndexReader::open(Box::new(directory))?);
    let hits = searcher.search(&TermQuery::new("body", "fox"), 10)?;
    for hit in &hits.score_docs {
        let title = searcher.reader().stored_field(hit.doc, "title");
        println!("{title:?} scored {:.3}", hit.score);
    }
    Ok(())
}
```

The repository has 28 runnable examples. `cargo run --example` lists them. Three show the
library: `store_roundtrip`, `index_roundtrip`, and `search`. Two run a stemmer, and the
others are the Rust halves of oracles.

## Layout

The crate mirrors Lucene's packages:

| Module | Lucene package | Content |
|---|---|---|
| `util` | `org.apache.lucene.util` | Value types, numeric primitives, FSTs, automata, point trees, packed integers |
| `store` | `org.apache.lucene.store` | The `Directory` abstraction and its inputs and outputs |
| `analysis` | `org.apache.lucene.analysis` | Tokenizers, filters, and analyzers, including Snowball and phonetic encoders |
| `document` | `org.apache.lucene.document` | The document and field model, and the queries of field types |
| `geo` | `org.apache.lucene.geo` | Geometry, coordinate encoding, and shape parsing |
| `codecs` | `org.apache.lucene.codecs` | File formats and their framing |
| `index` | `org.apache.lucene.index` | Index writing and reading |
| `search` | `org.apache.lucene.search` | Queries, scoring, sorting, highlighting, spell checking, and ranked results |
| `suggest` | `org.apache.lucene.search.suggest` | Suggesters built on FSTs |
| `facet` | `org.apache.lucene.facet` | Facet fields and counts |

The plan turns this crate into a Cargo workspace with one crate per Lucene module. Today's
module paths keep working. [docs/architecture.md](docs/architecture.md#workspace) shows
the target layout.

## Documents

### Specification

The [`specs/`](specs/README.md) folder is normative.

| Document | Content |
|---|---|
| [Decision log](specs/00-decisions.md) | Every decision, proposed default, and open point |
| [Product specification](specs/01-product-spec.md) | Goals, the meaning of "complete", requirements, releases, risks |
| [Scope](specs/02-scope.md) | Every Lucene module and the form in which it is ported |
| [Baseline](specs/03-baseline.md) | What the code does today, as measured |
| [Feature ledger](specs/04-feature-ledger.md) | The list of Lucene's features and how each one is counted |
| [Formats](specs/05-formats.md) | The index files, and what interchange with Java Lucene requires |
| [Engine requirements](specs/06-engine-requirements.md) | What the engine must be able to do, and the levels rucene-search needs |
| [Conformance](specs/07-conformance.md) | How behaviour, interchange, scale, speed, and safety are verified |
| [Plan for the engine](specs/08-plan-engine.md) | Milestones and work packages of the engine lane |
| [Plan for the other modules](specs/09-plan-breadth.md) | Work packages of the five breadth lanes |

### Explanation

The [`docs/`](docs) folder explains the specification.

| Document | Content |
|---|---|
| [Architecture](docs/architecture.md) | Crates, layers, how the engine works today and at the target |
| [Design](docs/design.md) | How each part of the engine meets its requirements |
| [Technical references](docs/technical-references.md) | Lucene sources by topic, papers, standards, and candidate crates |
| [Best practices](docs/best-practices.md) | Working rules for everyone who changes this repository |
| [Benchmarks](docs/benchmarks.md) | Measurement method, pass rules, and results |

Coding agents start at [AGENTS.md](AGENTS.md).

### API documentation

`cargo doc` builds the API documentation. A hosted copy is at
<https://nobuffer.dev/links/ruscene-docs>.

## Contributing

Contributions are welcome through issues and pull requests. Read
[docs/best-practices.md](docs/best-practices.md) first. The engine comes first in the
plan, so changes to the Lucene core are merged with priority.

## References and licence

ruscene follows Apache Lucene 10.6.0, tag `releases/lucene/10.6.0`, which is licensed
under Apache-2.0.

ruscene is licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE).

ruscene is not affiliated with the Apache Software Foundation. "Apache Lucene" is a
trademark of that foundation.
