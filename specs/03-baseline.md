# Baseline: the code at revision 19d6366

Status: measured on 2026-12-02 at revision `19d6366` of `main`.

This document records what ruscene does today. Every statement is a measurement, with the
method beside it, unless the text says that it comes from reading the sources. The plans
start from this state.

A coding agent pushes to `main` several times a day, so the numbers age quickly. The
tables marked as generated are refreshed by `specs/tools/lucene_ledger.py`. The other
measurements are refreshed by repeating the method.

## How the baseline was measured

- **Tree.** A copy of revision `19d6366`, exported with `git archive`. Nothing was built or
  changed inside the repository.
- **Machine.** A Linux workstation on x86_64 with 128 cores, Rust 1.96.1, and JDK 27.
- **Reference.** `lucene-core-10.6.0.jar` and `lucene-backward-codecs-10.6.0.jar` from
  Maven Central, and the source tag `releases/lucene/10.6.0`.
- **Not checked.** Formatting and Clippy lints. The workstation's Cargo has neither
  `cargo fmt` nor `cargo clippy`. The repository's CI runs both.

## Size and health

| Measure | Value | Method |
|---|---:|---|
| Rust source files under `src/` | 266 | `git ls-files` |
| Lines of Rust under `src/` | 169,613 | `wc -l` |
| Lines of Rust in `tests/`, `examples/`, `benches/` | 10,332, 10,328, 159 | `wc -l` |
| Lines of Java oracle programs under `tools/` | 4,871 | `wc -l` |
| Build of all targets, debug profile | 56 s | `cargo build --all-targets` |
| Tests that pass | 1,658 | `cargo test --all-features` |
| Tests that fail | 0 | Same run |
| Dependencies | 2 | `crc32fast` and `thiserror` in `Cargo.toml` |
| Uses of `unsafe` under `src/` | 0 | `git grep -w unsafe` |
| Threads started by the library | 0 | `git grep thread::spawn` |
| `unwrap`, `expect`, `panic!`, `unreachable!` outside test modules | 49, 104, 15, 4 | Counted before the first `#[cfg(test)]` of each file |

Of the 1,658 tests, 1,290 are unit tests inside `src/`. The rest are in 27 integration
test files and in documentation examples.

## Layout

The crate is a single package named `ruscene`. Its modules mirror Lucene's packages (I06).
The following table maps today's modules to the Lucene modules they belong to. Work
package E0-01 moves each row into its crate (D04).

| Module today | Lines | Lucene module it belongs to |
|---|---:|---|
| `store` | 2,046 | `core` |
| `codecs` | 14,046 | `core` |
| `index` | 6,938 | `core` |
| `search`, without the files listed below | 8,160 | `core` |
| `document` | 10,160 | `core` |
| `geo` | 9,318 | `core` |
| `util` | 16,692 | `core` |
| `analysis`, without the three directories listed below | 24,304 | `core` and `analysis-common` |
| `analysis/snowball_gen` | 27,296 | `analysis-common` |
| `analysis/en_kstem` | 29,176 | `analysis-common` |
| `analysis/phonetic`, with 128 data files | 5,188 | `analysis-phonetic` |
| `suggest` | 8,095 | `suggest` |
| `search/spell` | 2,970 | `suggest` |
| `search/intervals`, `spans`, `payloads`, `function_score`, `more_like_this` | 2,723 | `queries` |
| `search/highlighter` | 787 | `highlighter` |
| `search/query_parser` | 712 | `queryparser` |
| `search/facet`, `search/range_facet`, `facet` | 481 | `facet` |
| `search/join` | 203 | `join` |
| `search/grouping` | 180 | `grouping` |
| `lib`, `main`, `error` | 138 | - |

## How the engine works today

Three properties of the engine decide what the engine lane has to change (D02). The source
comments state the first one themselves.

| Property | Evidence |
|---|---|
| **Search is eager.** A query returns every matching document with its score, and the searcher ranks that list. | `Query::matches` in `src/search/query.rs` returns `Vec<(i32, f32)>`. The module comment says: "This port evaluates queries eagerly". |
| **A reader holds its segments in memory.** Opening a reader decodes stored fields, norms, term vectors, doc values, and live documents of every segment into collections. | The fields of `SegmentReader` in `src/index/index_reader.rs`: for example `stored: Vec<Vec<(String, String)>>` and `live: Vec<bool>`. |
| **The writer serves one thread.** Adding a document needs exclusive access to the writer, which buffers a whole segment in memory. | `IndexWriter::add_document(&mut self, ...)` in `src/index/index_writer.rs`, and the maps of `SegmentWriter`. |

Further properties that matter for interchange and for large indices:

- **Directories.** `FsDirectory` and `RamDirectory`. No memory-mapped directory exists. An
  input of `FsDirectory` shares one file position with its clones and slices, so they
  cannot be used independently. [The compound index on disk](#the-compound-index-on-disk)
  shows the effect.
- **Defaults.** A new writer packs no compound files and never merges. Lucene's defaults
  are compound files for new segments and the tiered merge policy. P25 asks for Lucene's
  defaults.
- **Merging.** A merge reads the source segments through a reader and rebuilds one
  segment in memory (`src/index/merge.rs`).
- **Offsets.** A token carries byte offsets into the UTF-8 text
  (`src/analysis/tokenizer.rs`). Java Lucene counts UTF-16 code units. The two agree only
  for ASCII text.
- **Terms.** The writer holds terms as `String`. Lucene terms are arbitrary bytes.

## Interchange with Java Lucene

### Method

`specs/tools/interop-probe/run.sh` writes the same 1,000 documents with each
implementation. It uses three variants:

| Variant | Fields | Files |
|---|---|---|
| basic | A tokenized text field, a keyword field, a stored field | One file per format |
| basic, compound | The same | Compound file |
| rich | The basic fields, plus a numeric doc-values field, a sorted doc-values field, and a one-dimensional point | One file per format |

For each variant the probe runs four checks:

- **Forward.** Java Lucene checks ruscene's index with `org.apache.lucene.index.CheckIndex`,
  with assertions enabled.
- **Reverse.** ruscene opens Java's index with `IndexReader::open`, looks up one term, and
  loads one stored field.
- **Two controls.** Each implementation reads the index it wrote itself.

### Result

No variant opens on the other side, and one variant does not open on its own side. Five
of the twelve checks pass.

| Check | Variant | Result | First failure |
|---|---|---|---|
| Forward | basic | Java reads the commit point: version 10.6.0, codec `Lucene104`, 1,000 documents. Opening the segment fails. | Java looks for `_0_Lucene104_0.psm`. ruscene wrote `_0.psm`. |
| Forward | basic, compound | Opening the segment fails. | Java rejects the `.cfe` file. Its header names the codec `RusceneCompound` where Java expects `Lucene90CompoundEntries`, and its checksum does not verify. |
| Forward | rich | Opening the segment fails. | As in the basic variant. |
| Reverse | basic | `IndexReader::open` fails. | "No such file or directory": ruscene looks for the unsuffixed names. |
| Reverse | basic, compound | `IndexReader::open` fails. | Codec mismatch: found `Lucene90CompoundEntries`, expected `RusceneCompound`. |
| Reverse | rich | `IndexReader::open` fails. | As in the basic variant. |
| Control, ruscene | basic | Passes. | - |
| Control, ruscene | basic, compound | `IndexReader::open` fails on ruscene's own index. | "corrupt index: codec footer mismatch" |
| Control, ruscene | rich | Passes. | - |
| Control, Java | all three | Passes: `CheckIndex` finds no problem. | - |

### The compound index on disk

The failing control was followed up with an experiment outside the probe. ruscene wrote
and reopened compound indices of 1 to 5,000 documents, with the basic and with the rich
fields, in both of its directories:

| Directory | Compound index | Index with one file per format |
|---|---|---|
| `RamDirectory` | Opens at every size | Opens at every size |
| `FsDirectory` | Fails at every size with the footer mismatch | Opens at every size |

The cause is in `src/store/fs_directory.rs`. A slice of a file input starts at the right
offset, but a later `seek` inside the slice goes to an absolute position of the whole
file. A slice also shares the operating-system file position with its parent, because it
is made with `File::try_clone`. The compound reader takes one slice per packed file and
seeks inside it.

The test suite does not see the failure. Every test of compound files, in `tests/` and
in `src/codecs/compound.rs`, uses the in-memory directory. The file-system directory is
tested at the storage level only, and its one slice test reads from the start of the
slice without a seek.

### What the result shows

- **Segment-level metadata is interchangeable.** Java reads ruscene's `segments_N` and
  `.si` files. The `.fnm` files of both sides carry the same per-field attribute names and
  values.
- **Per-field file names are not.** Java names the files of a per-field format
  `<segment>_<format>_<suffix>.<extension>`, for example `_0_Lucene104_0.doc` and
  `_0_Lucene90_0.dvd`. ruscene writes `_0.doc` and `_0.dvd`, and lists those names in the
  `.si` file.
- **The compound format is ruscene's own**, and on disk ruscene cannot read it back.
- **One file is missing.** Java writes a doc-values skip index, `.dvs`. ruscene does not.
- **Segment attributes are empty.** ruscene writes the diagnostics and the codec
  attributes of a segment as empty maps. Java's stored-fields reader requires the
  attribute `Lucene90StoredFieldsFormat.mode`. This finding comes from reading both
  sources. The probe stops before it reaches that point.
- **Later failures are unknown.** The probe stops at the first failure in each direction.
  It does not compare file contents.

The README of revision `19d6366` states that eleven formats are ported to Lucene's exact
byte layout, each with byte-level tests. The probe neither confirms nor contradicts that.
It shows that the formats do not yet add up to an index that can be exchanged, which is
why D06 adds end-to-end gates.

## Verification today

| Item | State |
|---|---|
| Oracle scripts | 25 scripts in 15 directories under `tools/`, with 27 Java programs |
| Oracle programs in Rust | 23 of the 28 examples |
| Fixtures | 78 files under `tests/data` |
| How oracles run | By hand. Each script expects a JDK unpacked at `target/jdk-21.0.13.1+2` and the jars under `target/lucene-jar`. |
| CI | Formatting, Clippy with warnings as errors, and `cargo test`. No Java. |
| Areas with an oracle directory | Token-stream-to-automaton conversion, shingles, Snowball and KStem stemmers, phonetic encoders, suggesters, spell checking and word breaking, geometry, document fields and their queries, UTF-32 automata, segment metadata |
| Areas without one | Index writing and reading as a whole, ranking and scoring, the codecs |

## Benchmarks today

The README of revision `19d6366` reports one run of `cargo bench` with 50,000 documents:
142,045 documents indexed per second, 1,133 term queries per second, 462 phrase queries
per second, and 466 boolean queries per second. The harness is the repository's own. No
Java Lucene number exists beside these figures, so they do not show how ruscene compares.

This baseline did not rerun the harness.

## Features with a namesake

The ledger tool looks for a ruscene type or module that carries the name of each Lucene
type. The result is a rough map of where work has started.

**A namesake is not a verified feature.** A type can share a name and differ in behaviour,
and a feature can exist under another name. No feature is verified yet, because the
oracle manifest that defines verification does not exist (P04).

<!-- generated:revision:begin -->
The generated tables and the data files describe ruscene at revision `19d6366` and
Lucene 10.6.0.
<!-- generated:revision:end -->

<!-- generated:baseline-modules:begin -->
| Lucene module | Types | Types with a namesake | Features | Features with a namesake |
|---|---:|---:|---:|---:|
| `analysis-common` | 507 | 182 (36%) | 381 | 233 (61%) |
| `analysis-icu` | 22 | 0 (0%) | 12 | 0 (0%) |
| `analysis-kuromoji` | 54 | 1 (2%) | 29 | 0 (0%) |
| `analysis-morfologik` | 6 | 0 (0%) | 4 | 0 (0%) |
| `analysis-nori` | 36 | 1 (3%) | 14 | 0 (0%) |
| `analysis-opennlp` | 17 | 0 (0%) | 8 | 0 (0%) |
| `analysis-phonetic` | 8 | 4 (50%) | 8 | 8 (100%) |
| `analysis-smartcn` | 18 | 0 (0%) | 4 | 0 (0%) |
| `analysis-stempel` | 17 | 0 (0%) | 4 | 0 (0%) |
| `backward-codecs` | 158 | 14 (9%) | 77 | 0 (0%) |
| `benchmark` | 116 | 2 (2%) | 0 | - |
| `benchmark-jmh` | 40 | 1 (2%) | 0 | - |
| `classification` | 15 | 0 (0%) | 15 | 0 (0%) |
| `codecs` | 86 | 1 (1%) | 25 | 0 (0%) |
| `core` | 1,186 | 256 (22%) | 778 | 222 (29%) |
| `core.tests` | 1 | 0 (0%) | 0 | - |
| `demo` | 16 | 0 (0%) | 0 | - |
| `expressions` | 17 | 0 (0%) | 6 | 0 (0%) |
| `facet` | 92 | 7 (8%) | 77 | 6 (8%) |
| `grouping` | 32 | 4 (12%) | 32 | 4 (12%) |
| `highlighter` | 90 | 11 (12%) | 85 | 10 (12%) |
| `join` | 29 | 3 (10%) | 15 | 3 (20%) |
| `luke` | 136 | 4 (3%) | 0 | - |
| `memory` | 1 | 0 (0%) | 1 | 0 (0%) |
| `misc` | 30 | 1 (3%) | 29 | 1 (3%) |
| `monitor` | 39 | 1 (3%) | 28 | 1 (4%) |
| `queries` | 156 | 28 (18%) | 134 | 37 (28%) |
| `queryparser` | 221 | 5 (2%) | 26 | 2 (8%) |
| `replicator` | 11 | 1 (9%) | 7 | 1 (14%) |
| `sandbox` | 113 | 1 (1%) | 70 | 1 (1%) |
| `spatial-extras` | 65 | 0 (0%) | 59 | 0 (0%) |
| `spatial-test-fixtures` | 1 | 0 (0%) | 0 | - |
| `spatial3d` | 103 | 0 (0%) | 54 | 0 (0%) |
| `suggest` | 74 | 37 (50%) | 78 | 38 (49%) |
| `test-framework` | 211 | 1 (0%) | 0 | - |
| **Total** | **3,724** | **566 (15%)** | **2,060** | **567 (28%)** |
<!-- generated:baseline-modules:end -->

The following table breaks `core` down by package.

<!-- generated:baseline-core:begin -->
| Package of `core` | Types | Lines | Types with a namesake |
|---|---:|---:|---:|
| `analysis` | 26 | 4,901 | 7 (27%) |
| `analysis.standard` | 4 | 1,466 | 1 (25%) |
| `analysis.tokenattributes` | 24 | 1,941 | 0 (0%) |
| `codecs` | 41 | 6,909 | 6 (15%) |
| `codecs.compressing` | 4 | 467 | 0 (0%) |
| `codecs.hnsw` | 10 | 1,152 | 0 (0%) |
| `codecs.lucene103.blocktree` | 11 | 5,799 | 2 (18%) |
| `codecs.lucene104` | 16 | 7,075 | 4 (25%) |
| `codecs.lucene90` | 17 | 7,710 | 1 (6%) |
| `codecs.lucene90.compressing` | 10 | 4,862 | 0 (0%) |
| `codecs.lucene94` | 1 | 480 | 0 (0%) |
| `codecs.lucene95` | 4 | 957 | 0 (0%) |
| `codecs.lucene99` | 8 | 3,482 | 0 (0%) |
| `codecs.perfield` | 4 | 1,436 | 0 (0%) |
| `document` | 91 | 21,020 | 31 (34%) |
| `document.column` | 15 | 1,605 | 0 (0%) |
| `geo` | 27 | 7,952 | 27 (100%) |
| `index` | 208 | 66,309 | 27 (13%) |
| `internal.hppc` | 27 | 11,727 | 0 (0%) |
| `internal.tests` | 6 | 351 | 0 (0%) |
| `internal.vectorization` | 9 | 1,280 | 0 (0%) |
| `search` | 222 | 44,491 | 43 (19%) |
| `search.comparators` | 8 | 2,027 | 0 (0%) |
| `search.knn` | 4 | 462 | 0 (0%) |
| `search.similarities` | 48 | 5,375 | 43 (90%) |
| `store` | 58 | 8,604 | 11 (19%) |
| `util` | 119 | 24,699 | 24 (20%) |
| `util.automaton` | 28 | 9,014 | 6 (21%) |
| `util.bkd` | 14 | 5,700 | 3 (21%) |
| `util.compress` | 2 | 755 | 2 (100%) |
| `util.fst` | 24 | 6,729 | 8 (33%) |
| `util.graph` | 1 | 294 | 0 (0%) |
| `util.hnsw` | 28 | 5,773 | 2 (7%) |
| `util.mutable` | 8 | 534 | 0 (0%) |
| `util.packed` | 52 | 9,855 | 8 (15%) |
| `util.quantization` | 7 | 1,692 | 0 (0%) |
<!-- generated:baseline-core:end -->

The following table counts the type names that ruscene defines.
[`data/ruscene-types.tsv`](data/ruscene-types.tsv) lists them. Names without a Lucene
counterpart are candidates for the extras register (P21). Many of them are nested Lucene
classes or Commons Codec encoders, which the tool does not match.

<!-- generated:baseline-extras:begin -->
| Measure | Value |
|---|---:|
| Distinct type names in ruscene | 778 |
| With a same-named Lucene type | 475 |
| Without one | 303 |
<!-- generated:baseline-extras:end -->

## History

- The repository held a 95-line skeleton from May 2023 until the coding agent's work was
  pushed.
- All 312 later commits are dated 2026-11-30 to 2026-12-02 and carry one author identity,
  `vitorx86-opencode`.
- The agent works on `feature/*` and `swarm/lane/*` branches and merges them into `main`.
  On 2026-12-02 every remote branch was fully merged.
- No specification, plan, or agent instruction file existed in any branch.

## What the baseline means for the plan

1. The interchange gate comes first (GE1). Its first blockers are known: per-field file
   names, the compound format, the doc-values skip index, and the segment attributes.
2. The engine lane changes how readers, search, and the writer work inside, while the
   modules above keep their place (D02).
3. Three conventions change once, before other work builds on them: offsets, terms, and
   writer sharing (O02).
4. The oracles move into one harness that CI can run (P19).
5. The storage layer gets its conformance suite before formats are trusted on disk
   (E0-08). The suite must cover clones and slices with seeks.
6. The modules that already exist for other Lucene modules move to their crates (D04).
