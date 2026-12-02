# Conformance and acceptance

Status: draft 1, 2026-12-02.

This document states how the project proves that ruscene behaves like Java Lucene,
exchanges indices with it, scales, runs as fast, and loses no data. It implements D06 and
D07. Every milestone in the plans closes on a gate defined here.

## Principles

1. **The reference is executable.** Java Lucene 10.6.0 runs next to ruscene in every
   conformance job. Expected behaviour is observed, not remembered.
2. **Whole beats part.** A feature is proved by what a user sees: an index that opens on
   the other side, a result list that is equal. Tests of single pieces support that proof
   and do not replace it. The baseline shows why
   ([03-baseline.md](03-baseline.md#what-the-result-shows)).
3. **Evidence is recorded.** A feature counts as verified only when the oracle manifest
   links it to a green oracle (P04).
4. **Fixtures and live runs.** Fixtures let `cargo test` run without Java. A CI job
   reruns every oracle against the jars and fails when a fixture differs (D06).
5. **Gates are automated.** A gate is a set of commands with a pass or fail result.
6. **Deviations are registered.** Intended differences live in one file and need the
   owner's approval.

## Reference kit

The reference kit is everything a conformance job fetches. Nothing in it is committed.

| Item | Source | Today |
|---|---|---|
| JDK 21 or newer | A pinned download | The oracle scripts expect a JDK unpacked at `target/jdk-21.0.13.1+2` |
| Lucene 10.6.0 jars, one per module | `org.apache.lucene:lucene-*:10.6.0` on Maven Central | The scripts expect them under `target/lucene-jar` |
| Lucene 10.6.0 sources | Tag `releases/lucene/10.6.0` | Used by the ledger tool and as the source of test cases |
| Indices written by earlier releases | 415 zipped indices in Lucene's `backward_index` test resources | Not used yet |
| Text corpus | `europarl.lines.txt.gz` in Lucene's test framework, and the corpora of the benchmark method | Not used yet |

Work package E0-02 replaces the hard-coded paths by one fetch script and one harness
(P19).

## Layers

The following table lists the verification layers from the smallest to the largest.

| Layer | Proves | Compared with | Runs |
|---|---|---|---|
| Unit and property tests | A module meets its own contract | The module's specification | Every commit |
| Oracles from fixtures | A feature behaves like the reference | Checked-in traces | Every commit |
| Live oracles | The fixtures are true | Java Lucene, run in the job | Every push to `main`, and nightly in full |
| Format suite | Files are byte-identical for deterministic writes (R-I3) | Files that Java writes in the job | Nightly |
| Interchange suite | Indices move in both directions (R-I1, R-I2, R-I4, R-I5) | Java `CheckIndex` and a Java searcher | Nightly, and on every change to a codec |
| Differential search | Whole result lists are equal on generated data (R-B2) | A Java searcher | Nightly |
| Analysis conformance | Token streams are equal on corpora (R-B3) | Java analyzers | Nightly |
| Durability and concurrency | R-D1, R-C1, R-C2 | A model of acknowledged operations | Nightly, and a long campaign at gates |
| Scale | R-S1, R-S2 | Fixed limits | At gates |
| Speed and memory | R-P1 to R-P3 | Java Lucene under the same limits | At gates and weekly |
| Fuzzing | R-D2, R-X2 | - | Continuously, time-boxed |
| Policy checks | `unsafe` and threads stay in their places, and the build works on both architectures (R-X1, R-C3, R-T1) | The allow-lists and the build matrix | Every commit |
| Downstream contract | R-K1 | rucene-search's engine contract suite | At every gate that maps to a level |

## Oracles

### Anatomy

An oracle has three parts:

- A **Java program** that drives Lucene 10.6.0 through a list of cases and prints one
  trace line per case.
- A **Rust program** that drives ruscene through the same cases and prints the same
  format.
- A **case list** that both read, generated from a seed or written by hand.

The repository already works this way (I07): 27 Java programs under `tools/`, and 23
Rust programs under `examples/`. The rules below turn the practice into a harness.

### Rules

1. **Traces are exact.** A trace prints integers, bytes in hexadecimal, and strings. A
   floating-point value is printed as its bit pattern when both sides must agree exactly,
   and as a decimal with the tolerance of P15 when they need not.
2. **Cases come from Lucene's tests first.** For a feature with an upstream test class,
   the oracle takes its cases from that class and names it in the manifest (D06). The
   test is a source of cases. It is not ported.
3. **Cases cover text beyond ASCII.** Every oracle that handles text includes characters
   outside the Basic Multilingual Plane, so that offset and length differences show (P06).
4. **Every oracle is in the manifest.** The manifest is one file with one row per oracle:
   its name, the ledger rows it covers, the upstream test classes its cases come from, its
   two entry points, and its fixture.
5. **A feature without an oracle is not verified**, whatever else is known about it.
6. **A fixture is produced by Java only.** No fixture is written by hand or by ruscene.

### Oracle recipes

Each behaviour family has one recipe that says what the trace contains.

| Families | The trace contains |
|---|---|
| `query`, `scoring`, `similarity`, `interval`, `function`, `rescorer`, `payload-function`, `more-like-this`, `join`, `grouping`, `monitor`, `sandbox` | For a seeded index and seeded requests: the matching documents in order with their scores, the hit count, and the explanations of sampled hits |
| `query-parser` | For each input string: the text form of the parsed query, or the error |
| `analyzer`, `tokenizer`, `token-filter`, `char-filter`, `stemmer`, `normalizer`, `analysis-factory`, `synonym`, `dictionary`, `hunspell`, `collation`, `payload-encoder`, `token-attribute` | For each input text: every token with its term bytes, position increment, position length, offsets, type, payload, and flags |
| `format` | Identical bytes for deterministic writes, and the values read back from files the other side wrote |
| `field` | The terms, points, doc values, and stored values that each field kind produces, read back by the other side |
| `directory`, `lock` | The conformance suite of the test-support crate, and mutual exclusion between a Java process and a ruscene process on the same lock |
| `index-writer`, `index-reader`, `searcher`, `index-access`, `index-tool`, `merge-policy`, `merge-scheduler`, `deletion-policy`, `manager` | A seeded script of operations applied to both sides. After each step: the visible documents, the commit contents, and, for deterministic policies, the chosen merges. |
| `collector`, `sort`, `query-cache` | The collected hits and counts for seeded requests |
| `facet`, `suggester`, `spell`, `highlighter`, `classification`, `expression`, `memory-index`, `misc`, `replication` | The public result on seeded inputs: counts, suggestions with weights, fragments, classes, values |
| `geometry`, `spatial`, `spatial3d` | Encodings, relations, and query results on seeded shapes |
| `automaton`, `fst` | Accepted and rejected strings, and the bytes of compiled structures |
| Every `extension` row | The same small implementation on both sides: a subclass in the Java program, and its counterpart through ruscene's extension interface in the Rust program. The trace shows what the engine does with it. [06-engine-requirements.md](06-engine-requirements.md#extension-interfaces) lists what the pair must exercise. |

One oracle may cover several `extension` rows when ruscene serves them through one
interface (D01).

### Existing oracles

The 25 scripts of today move into the harness in work package E0-02. Each one gets a
manifest row. Until then no ledger row is verified.

## Interchange suite

[05-formats.md](05-formats.md#interchange-requirements) defines the matrix and the gate
at which each cell must pass. The suite has four parts:

1. **Forward.** ruscene writes each cell. Java `CheckIndex` runs with assertions enabled
   and must report no problem. A Java searcher runs the cell's requests.
2. **Reverse.** Java writes each cell. ruscene opens it, ruscene's own checker runs, and
   the results must equal Java's.
3. **Alternating.** Both add documents, delete, and merge in turns on one index.
4. **Old formats.** ruscene opens the indices of Lucene's `backward_index` resources.
   Supported ones must return the documents their upstream test expects. Unsupported ones
   must fail with the too-old error (R-I5).

`specs/tools/interop-probe` is the first version of parts 1 and 2. It covers three cells.

## Differential search

A generator produces scenarios from a seed: field definitions, documents, deletes, and
requests. The harness builds the same index on both sides and compares the results.

- **Coverage.** Every query family, sorting, paging with search-after, hit-count
  thresholds, collectors, and explanations.
- **Tolerances.** Scores are equal within a relative 1e-5 (P15). Bit-equal scores are not
  required. Hit counts are equal, including the relation "greater than or equal".
- **Ties.** Documents that Java ranks with equal sort keys, or with scores closer than the
  tolerance, form a group that is compared as a set. Inside a group ruscene orders by
  document number, as Lucene does.
- **Index shape.** The scenario fixes the segment structure, so that both sides hold the
  same documents in the same segments.
- **Shrinking.** A failing seed is reduced to a minimal scenario and becomes a regression
  oracle.

## Analysis conformance

Every analysis component runs over fixed corpora on both sides: every registered name with
its default arguments, every analyzer class, and the argument combinations that Lucene's
factory tests use. The trace is the token recipe above. The corpora include each
component's language and mixed-script text.

## Durability and concurrency

- **Crash safety.** The fault-injecting directory fails, truncates, or drops unsynced
  writes at random points during indexing, flushing, merging, and committing. After each
  fault the index must reopen at the last completed commit, on both ruscene and Java
  (R-D1).
- **Concurrency.** Many threads add, update, delete, reopen, and search. A model records
  every acknowledged operation. The final index must equal the model (R-C1, R-C2).
- **Corruption.** Flipped and truncated bytes in every file type must produce the
  corruption error (R-D2).

## Scale

The scale gate uses an index that is larger than memory (R-S1): 20 GB of index in a
container limited to 2 GB.

| Step | Passes when |
|---|---|
| Open a reader | It completes, and the reader's heap stays within R-S2 |
| Run the query tasks | They complete with correct results and without exceeding the limit |
| Force a merge | It completes without exceeding the limit |
| Commit and reopen | They complete |

Java Lucene builds the index once, so that the two read steps do not depend on ruscene's
writer. The merge and commit steps run ruscene's writer on a copy of that index.
[docs/benchmarks.md](../docs/benchmarks.md#scale-gate) assigns the steps to gates, and its
section on footprint states how R-S2 is measured.

## Speed and memory

[docs/benchmarks.md](../docs/benchmarks.md) defines the tasks, the environment, and the
report. It assigns each task to a gate and states whether R-P1 or R-P2 judges its speed.
R-P3 judges the memory of every task. All three are judged on the median of at least
three runs (P15).

## Fuzzing

Fuzz targets cover every decoder of external bytes: each file format reader, the commit
point, the compound file, stored-field decompression, the query parsers, the expression
parser, dictionary loaders, and analysis factories with arbitrary arguments. A target
fails on a panic, a hang, or unbounded memory growth. Work package E0-10 sets up the
harness, and each later package adds the targets of its own decoders.

## Downstream contract

rucene-search owns a contract suite with golden files from Java Lucene. ruscene runs it at
every gate that maps to a contract level
([06-engine-requirements.md](06-engine-requirements.md#rucene-search-levels)) and records
the result for rucene-search to pin.

## Gates

A milestone closes when its gate passes. The gate tables use four phrases:

- **"The rows of a milestone"**, or of a lane, are the ledger rows whose work package
  belongs to it. A gate that requires them to be verified checks R-B1, and R-E1 for the
  `extension` rows among them.
- **"The cells of a stage"** are the cells of the interchange matrix that
  [05-formats.md](05-formats.md#interchange-requirements) assigns to that gate.
- **"The speed and memory rules hold on the gate's tasks"** means that R-P1 or R-P2, and
  R-P3, hold on every task that [docs/benchmarks.md](../docs/benchmarks.md#tasks) assigns
  to the gate.
- **"Contract level L passes"** means that rucene-search's contract suite for that level
  passes (R-K1).

### Engine lane

| Gate | Milestone | Passes when |
|---|---|---|
| GE0 | E0 Foundations | The workspace builds on stable Rust for both architectures, and every test of the baseline passes in the new layout (R-T1). The harness runs every existing oracle live in CI. The interchange and differential harnesses run and report. Java baselines exist for every benchmark task. CI checks the ledger and runs the policy checks (R-X1, R-C3). The convention changes of O02 are merged. |
| GE1 | E1 Interchangeable index | The interchange suite passes in parts 1 to 3 for the cells of stage GE1 (R-I1, R-I2, R-I4), and the format suite passes for the same cells (R-I3). The rows of E1 are verified. Contract level L0 passes. |
| GE2 | E2 Lazy readers | R-S2 holds. The open and query steps of the scale gate pass (R-S1). Every read capability returns the same values as Java on Java-written indices. The corruption campaign and the fuzz targets of the format readers end without a finding (R-D2, R-X2). The rows of E2 are verified. |
| GE3 | E3 Streaming search | The differential search campaign ends without a finding (R-B2). The speed and memory rules hold on the gate's tasks. The extension example crate passes (R-E1). The rows of E3 are verified. |
| GE4 | E4 Concurrent writer | The durability and concurrency campaigns end without a finding (R-C1, R-C2, R-D1). The interchange and format suites pass for the cells of stage GE4. The speed and memory rules hold on the gate's tasks. The merge and commit steps of the scale gate pass (R-S1). The rows of E4 are verified. Contract level L1 passes. |
| GE5 | E5 Analytics access | The analytics scenarios of the differential suite pass. The speed and memory rules hold on the gate's tasks. The rows of E5 are verified. |
| GE6 | E6 Vectors | The interchange and format suites pass for the cells of stage GE6. Recall equals Java's at equal parameters within 0.01. The speed and memory rules hold on the gate's tasks. The rows of E6 are verified. |
| GE7 | E7 Replication hooks | Contract level L5 passes. The speed and memory rules hold on the gate's task. The rows of E7 are verified. |
| G-1.0 | E8 Completion | The release criteria of [01-product-spec.md](01-product-spec.md#release-criteria) hold. |

Contract levels L2, L3, and L4 also need rows of lane packages.
[06-engine-requirements.md](06-engine-requirements.md#rucene-search-levels) names the gate
and the packages after which each of them passes.

### Breadth lanes

| Gate | Lane | Passes when |
|---|---|---|
| GA | Analysis | Every registered analysis name resolves. Analysis conformance passes for every component (R-B3). The rows of lane A are verified. |
| GQ | Query modules | The rows of lane Q are verified. The differential suite includes the lane's query families. The speed and memory rules hold on the lane's tasks. |
| GG | Spatial | The rows of lane G are verified. |
| GC | Codecs | Part 4 of the interchange suite passes (R-I5), and an old index upgrades to the current format. The alternative codecs pass parts 1 and 2. The rows of lane C are verified. |
| GT | Tools | Every function of [02-scope.md](02-scope.md#tool-functions) has a scripted check that passes. |

A lane gate passes when every package of the lane is done. The plan defines when a
package is done ([08-plan-engine.md](08-plan-engine.md#definition-of-done)).

## Deviation register

The file `conformance/deviations.md` lists every intended difference from the reference.
An entry holds an identifier, the affected features, the difference, the reason, and the
decision that allows it. Two deviations are known before the register exists:

| ID | Deviation | Reason |
|---|---|---|
| DEV-1 | The diagnostics of a segment identify the ruscene build where Java's identify the Java runtime. | No Java runtime exists. See [05-formats.md](05-formats.md#what-ruscene-writes-about-itself). |
| DEV-2 | Error messages differ in wording from Java's exception messages. | D01. The error kinds are the same (X-2). |

The adapted forms of D03 are scope, not deviations.
[02-scope.md](02-scope.md#adapted-modules) records them.

## Extras register

The file `conformance/extras.md` lists every public item of ruscene that has no Lucene
counterpart, with the reason it exists (P21). The ledger tool supplies candidates in
[`data/ruscene-types.tsv`](data/ruscene-types.tsv).

## Continuous integration tiers

| Tier | Trigger | Content |
|---|---|---|
| Commit | Every change | Format, lint, unit tests, oracles from fixtures, the ledger check, the policy checks |
| Push | Every push to `main` | Live oracles for the crates that changed, and the interchange probe |
| Nightly | Once a day | All live oracles, the format and interchange suites, differential search, analysis conformance, durability and concurrency, time-boxed fuzzing |
| Gate | Before closing a milestone | Scale, speed, and memory; long durability, concurrency, and fuzzing campaigns; the downstream contract suite |

Today's CI is the commit tier without oracles from a harness: formatting, Clippy, and
`cargo test`.
