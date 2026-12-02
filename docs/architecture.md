# Architecture

Status: draft 1, 2026-12-02. This document explains the specification in
[`specs/`](../specs/README.md). When the two disagree, the specification wins.

## Scope

This document describes how ruscene is structured: the crates, the layers inside the
engine, how a document becomes an index, how a query becomes a result, and how the
structure of today grows into the complete port. [design.md](design.md) describes the
mechanisms.

It describes two states and marks which is which:

- **Today**: revision `19d6366`, as [specs/03-baseline.md](../specs/03-baseline.md)
  measures it.
- **Target**: what the gates of the specification require.

The reader should know what an inverted index, a segment, and a codec are.

## Design drivers

Seven decisions shape the architecture. The identifiers refer to
[specs/00-decisions.md](../specs/00-decisions.md).

| Driver | Consequence for the architecture |
|---|---|
| Behaviour-complete, no class parity (D01) | The structure is ruscene's own. Lucene's names identify behaviour, not types that must exist. |
| Scale and speed inside the current design (D02) | Module paths and entry points stay. What changes is inside: readers, matching, and the writer. |
| A workspace that mirrors Lucene's modules (D04) | One crate per Lucene module, and a facade that keeps today's paths. |
| Oracles and end-to-end gates (D06) | A harness crate and a reference kit sit beside the library. Java runs in CI, never in the library. |
| Interchange with Java Lucene (P05) | File names, framing, and bytes are Lucene's. ruscene defines no format of its own. |
| Parity on speed, half the memory (D07) | Memory-mapped reads, bounded buffers, and vector instructions in two confined modules. |
| rucene-search's engine contract (I03) | The engine exposes capabilities in the order that contract needs them. |

## System context

```mermaid
flowchart LR
    App["Applications and rucene-search"] -->|"Rust API"| Facade["ruscene (facade)"]
    Facade --> Core["ruscene-core"]
    Facade --> Mods["Module crates: analysis, queries, facet, ..."]
    Mods --> Core
    Core -->|"Directory"| Files["Index files in Lucene's formats"]
    Java["Java Lucene 10.6.0"] <-->|"reads and writes the same files"| Files
    Oracle["ruscene-oracle and the reference kit"] -.->|"runs both, compares traces"| Core
    Oracle -.-> Java
```

ruscene is a library. It opens no socket, and it starts threads only inside two background
components that the caller can bound or replace (P14). Java Lucene appears twice: as a
peer that shares index files, and as the reference inside the conformance jobs.

## Workspace

**Today** the repository is one package, `ruscene`, whose modules mirror Lucene's
packages. Code of several Lucene modules lives together in it.

**Target** (D04, P01): a Cargo workspace.

```text
ruscene/                      facade: today's module paths, features per module
crates/
  ruscene-core/               Lucene core: store, util, codecs, index, search,
                              analysis base, document, geo
  ruscene-analysis-common/    one crate per Lucene module ...
  ruscene-analysis-*/
  ruscene-queries/  ruscene-queryparser/  ruscene-highlighter/  ruscene-join/
  ruscene-grouping/ ruscene-suggest/      ruscene-facet/        ruscene-memory/
  ruscene-misc/     ruscene-sandbox/      ruscene-monitor/      ruscene-classification/
  ruscene-expressions/  ruscene-replicator/
  ruscene-spatial3d/    ruscene-spatial-extras/
  ruscene-backward-codecs/  ruscene-codecs/
  ruscene-test-framework/   ruscene-demo/
  ruscene-luke/  ruscene-benchmark/  ruscene-benchmark-micro/      binaries
  ruscene-oracle/             the oracle harness
conformance/                  interchange and differential suites, registers
bench/                        the bench lab
specs/  docs/                 this specification and its explanation
```

The rules of the workspace are:

- **Dependencies follow Lucene.** A crate depends on the crates of the modules that its
  Lucene module depends on. `ruscene-core` depends on no other crate of the workspace.
- **The facade re-creates today's paths.** `ruscene::store` comes from the core,
  `ruscene::suggest` from `ruscene-suggest`, and `ruscene::analysis::phonetic` from
  `ruscene-analysis-phonetic`. A user who writes against today's crate keeps compiling.
- **Features select modules.** The facade has one feature per module crate. Dictionaries
  come only with the crates that need them, so a user who does not analyse Japanese does
  not link 9 MB of dictionary.
- **Tools are binaries.** The index inspector and the benchmark runner are separate
  crates, so the library carries none of their dependencies.

The following diagram shows the dependencies between the groups of crates.

```mermaid
flowchart TB
    Core["ruscene-core"]
    AC["ruscene-analysis-common"] --> Core
    AL["Language crates: icu, kuromoji, nori, smartcn, stempel, morfologik, opennlp, phonetic"] --> AC
    Q["ruscene-queries"] --> Core
    QP["ruscene-queryparser"] --> Q
    HL["ruscene-highlighter"] --> Q
    HL --> Mem["ruscene-memory"]
    G["ruscene-grouping"] --> Q
    J["ruscene-join"] --> Core
    S["ruscene-suggest"] --> AC
    F["ruscene-facet"] --> Core
    Mon["ruscene-monitor"] --> Mem
    Mon --> AC
    Mem --> Core
    Sp3["ruscene-spatial3d"] --> Core
    SpX["ruscene-spatial-extras"] --> Sp3
    BC["ruscene-backward-codecs"] --> Core
    Cod["ruscene-codecs"] --> Core
    TF["ruscene-test-framework"] --> Cod
    Facade["ruscene (facade)"] --> Core
    Facade --> AC
    Facade --> Q
    Facade --> S
```

The arrows are a subset of Lucene's own module dependencies, read from its build files.

## Layers of the engine

Inside `ruscene-core` the modules have the following responsibilities, from the top down.

| Module | Responsibility |
|---|---|
| `search` | Queries, matching, scoring, collection, sorting, caching |
| `index` | The writer, the readers, commits, merges, segment metadata |
| `codecs` | One reader and one writer per file format; the registry of formats |
| `document`, `analysis` | The document and field model; the token model and the standard analyzer |
| `store` | Directories, inputs, outputs, locks |
| `util`, `geo` | Byte strings, bit sets, packed integers, FSTs, automata, point trees, graphs, geometry |

The modules are layers of responsibility, not a strict dependency order. As in Lucene,
`document` offers query factories that live in `search`, and `codecs` and `index` know
each other. This structure exists today, and it stays.

## How the engine works today

```mermaid
flowchart LR
    Doc["Document"] --> W["IndexWriter (one thread)"]
    W --> Buf["SegmentWriter: whole segment in maps"]
    Buf -->|"commit"| Files["Segment files"]
    Files -->|"open: decode everything"| R["IndexReader: segments in memory"]
    Q["Query"] -->|"matches(): every (doc, score)"| R
    R --> Rank["IndexSearcher ranks the full list"]
    Rank --> Top["Top documents"]
```

Three properties follow, and the baseline documents each:

- Search cost grows with the number of matches, not with the number of results asked for.
- Reader memory grows with the index.
- Indexing uses one core.

## How the engine works at the target

The entry points and the module layout are the same. The inside of three boxes changes
(D02).

### Reading

```mermaid
flowchart LR
    Commit["segments_N"] --> Reader["Reader: metadata only"]
    Reader --> Leaf["One leaf per segment"]
    Leaf -->|"on demand"| Terms["Terms and postings iterators"]
    Leaf -->|"on demand"| DV["Doc values, norms, points"]
    Leaf -->|"on demand"| SF["Stored fields and term vectors of one document"]
    Terms --> Map["Mapped files, held by the page cache"]
    DV --> Map
    SF --> Map
```

A reader opens by reading the commit point and the metadata of each format. Everything
else is read when a caller asks for it, through the directory.

### Searching

```mermaid
flowchart LR
    Query["Query"] --> Plan["Per segment: an iterator over matches that can skip"]
    Plan --> Coll["Collector: keeps the best k, tracks the weakest score"]
    Coll -->|"minimum competitive score"| Plan
    Plan -->|"skips blocks whose best possible score is too low"| Plan
    Coll --> Top["Top documents"]
```

A query no longer returns a list. It yields matches in document order, and the collector
decides which ones are worth a score. The feedback arrow is what makes a top-10 query on
a large index cheap.

### Writing

```mermaid
flowchart LR
    T1["Thread 1"] --> B1["Buffer 1"]
    T2["Thread 2"] --> B2["Buffer 2"]
    B1 -->|"flush by memory"| Seg["New segments"]
    B2 --> Seg
    Seg --> Merge["Merges: read lazily, write as they go"]
    Merge --> Seg
    Seg -->|"two-phase commit"| Commit["segments_N"]
    Seg -->|"near-real-time"| NRT["Reader that sees uncommitted segments"]
```

Each indexing thread fills its own buffer, so threads do not wait for each other. Buffers
become segments when memory runs out, not only at commit.

## What stays and what changes

| Part | Stays | Changes |
|---|---|---|
| Module paths and entry points | `store`, `codecs`, `index`, `search`, `analysis`, `document`, `geo`, `util`; `IndexWriter`, `IndexReader`, `IndexSearcher` | They are re-exported by the facade from `ruscene-core`. |
| Query types | Their names and constructors | How they execute: iterators instead of lists |
| Readers | The questions they answer | They answer from files on demand. Methods that return whole collections become conveniences over iterators. |
| Writer | Its operations | Shared access, per-thread buffers, flush by memory |
| Formats | The eleven format modules | File names, the compound format, the registry, and whatever the interchange suite finds |
| Tokens | The token model | Offsets in UTF-16 code units; terms as bytes |
| Oracles | The practice | One harness, a manifest, live runs in CI |

## The index on disk

ruscene writes Lucene's index layout and nothing else.
[specs/05-formats.md](../specs/05-formats.md) lists the files. Two rules follow for the
architecture:

- **No private formats.** A format or a codec name that Lucene does not know makes an
  index unreadable for Java. Anything ruscene needs to remember must fit into Lucene's
  own structures, for example a diagnostics key.
- **Names are registered.** A segment records the name of its codec and of each
  per-field format. The registry of formats in `codecs` resolves them, as Lucene's
  service loading does.

## Threads and memory

- **Threads.** The library is synchronous. Parallel search runs on an executor that the
  caller supplies. Merges run on a scheduler that the caller chooses: the concurrent
  scheduler, which owns a bounded set of threads, the serial one, or the caller's own
  (P14).
- **Heap.** Long-lived heap is metadata: field infos, term-index roots, the tables of the
  formats. Each structure reports its size.
- **Page cache.** Index data stays in memory-mapped files. This is why the memory gate
  can ask for half of Java's footprint: nothing is copied onto a managed heap.
- **Buffers.** The writer's buffers are bounded by a setting. So are caches.

## `unsafe` and dependencies

Today the library has no `unsafe` and two dependencies. The target keeps both small
(P09, P10):

- Two modules may contain `unsafe`: the memory-mapping module in `store`, and the SIMD
  kernels in `util`. Each has a safe fallback that the tests run against.
- A dependency enters through an allow-list with its licence and its effect on build
  time and binary size.

## Conformance architecture

```mermaid
flowchart LR
    Cases["Case list (seeded or from Lucene's tests)"] --> JavaSide["Java program on Lucene 10.6.0"]
    Cases --> RustSide["Rust program on ruscene"]
    JavaSide --> TraceJ["Trace"]
    RustSide --> TraceR["Trace"]
    TraceJ --> Cmp["Compare"]
    TraceR --> Cmp
    TraceJ -->|"checked in"| Fix["Fixture"]
    Fix -->|"cargo test, no Java"| RustSide
    Cmp --> Man["Manifest: which ledger rows this oracle verifies"]
```

Three suites build on the same kit: the interchange suite, which passes index
directories between the two sides; the differential suite, which generates scenarios;
and the bench lab, which runs both under the same limits.
[specs/07-conformance.md](../specs/07-conformance.md) defines them.

## Alternatives not chosen

| Alternative | Reason for rejection |
|---|---|
| Port Lucene class by class | D01. The owner chose behaviour over structure. |
| Keep the eager, in-memory engine | D02. rucene-search needs indices larger than memory and speed parity. |
| One crate with features | D04. Build times for agents, and what rucene-search links. |
| Own index formats, with a converter to Lucene's | P05. Interchange is the stated purpose of the repository. |
| Call Java Lucene through a bridge for missing features | P10. No JVM in the library. |
| Port Lucene's test suite | D06. Oracles compare with the reference directly. |
