# Product specification

Status: draft 1, 2026-12-02.

## Summary

ruscene is a search library written in Rust that does what Apache Lucene 10.6.0 does. It
reads and writes Lucene's index files, so an index moves freely between ruscene and Java
Lucene. It is the engine under rucene-search, an OpenSearch-compatible server.

The port is **behaviour-complete** (D01): every Lucene feature exists in ruscene and gives
the same results. ruscene does not copy Lucene's classes or methods. It keeps its own
architecture and changes its internals only where scale and speed require it (D02).

Three kinds of evidence close the work (D06, D07):

- **Oracles**: for every feature, ruscene and Java Lucene print the same trace.
- **Interchange**: Java Lucene checks and opens the indices ruscene writes, and the
  reverse.
- **Gates** on scale, speed, and memory against Java Lucene on the same machine.

## Context

### What exists

On 2026-12-02 the repository holds a working library, written by a coding agent in 312
commits between 2026-11-30 and 2026-12-02. [03-baseline.md](03-baseline.md) measures it at
revision `19d6366`. In short:

- One crate, 266 source files, 169,613 lines of Rust, two dependencies, no `unsafe`.
- 1,658 tests pass and none fails.
- Lucene-shaped modules for storage, codecs, indexing, search, analysis, documents,
  geometry, suggesters, and facets.
- Eleven file formats that the README of that revision describes as ported byte for
  byte, and 25 oracle scripts against Lucene 10.6.0.

The baseline also shows three gaps that shape this specification:

- **The engine is a model of Lucene, not yet an engine of its scale.** A query returns
  every matching document with its score. A reader decodes each segment into memory when
  it opens. The writer serves one thread.
- **No index moves between ruscene and Java Lucene yet.** Java reads ruscene's commit
  point and then fails to open the segment. ruscene fails on every index Java writes. It
  also fails to reopen a compound index that it wrote to disk itself.
- **Coverage is early.** 567 of the 2,060 features of Lucene have a namesake in ruscene,
  and no feature is verified in the sense of this specification.

### Where ruscene sits

rucene-search builds on ruscene and writes no Lucene-level code itself. Its specification
gates each of its milestones on a level of an **engine contract** that ruscene must pass
(I03). [06-engine-requirements.md](06-engine-requirements.md) maps those levels to the
gates of this specification.

### The size of the reference

Lucene 10.6.0 has 35 source modules with 4,086 source files and 882,999 lines of Java.
Its own tests are 1,931 files with 493,645 lines. 53 MB of resources, mostly dictionaries,
ship with it. [02-scope.md](02-scope.md#sizes) breaks the numbers down by module.

## Goals

1. Provide every feature of the feature ledger, with results equal to Java Lucene's (D01).
2. Exchange indices with Java Lucene 10.6.0 in both directions, and read the older index
   formats that Lucene 10.6.0 reads.
3. Search an index larger than memory, index from many threads, and serve
   near-real-time readers (D02).
4. Match Java Lucene's speed within 5% and use at most half of its memory (D07).
5. Pass every level of rucene-search's engine contract (I03).
6. Keep the public API and the module layout of today wherever the requirements allow
   (D02).
7. Keep the code auditable: typed errors, no panic on bad data, and `unsafe` confined to
   named modules.

## Non-goals

- **Mirroring Lucene's classes and methods.** A feature may be reached through a different
  type, a function, or a module (D01).
- **Porting Lucene's test suite.** Lucene's tests are a source of cases for oracles (D06).
- **Running Java code.** ruscene loads no Java plugin, and no default feature links a JVM
  (P10).
- **A desktop interface for Luke.** The index inspector is a command-line tool (D03).
- **Training models.** `analysis-opennlp` loads and applies models. It does not train them
  (O04).
- **Tracking Lucene's main branch.** The reference stays at 10.6.0 until the release
  criteria hold (P17).

## Definition of complete

ruscene is complete when all of the following hold:

1. Every row of the feature ledger is `verified` or carries a registered deviation.
2. Every engine gate from GE0 to GE7 and every lane gate of
   [07-conformance.md](07-conformance.md#gates) passes.
3. Every level of rucene-search's engine contract passes.

A feature is `verified` when the oracle manifest names an oracle that covers it and that
oracle is green in the live CI job. [04-feature-ledger.md](04-feature-ledger.md) defines
the rows, and [07-conformance.md](07-conformance.md#oracles) defines the manifest.

## Compatibility contract

ruscene is **behaviour-compatible** with the reference. The contract has an included part
and an excluded part.

The contract includes:

- **Features.** Everything in the feature ledger: queries, analysis components, field
  types, file formats, directories, merge and deletion policies, collectors, sorting,
  suggesters, highlighters, facets, and the operations of the hub types.
- **Results.** For the same documents and the same request, the same matching documents in
  the same order, with scores equal within the tolerance of P15.
- **Analysis output.** The same tokens: term bytes, positions, position lengths, offsets,
  types, payloads, and flags.
- **Index files.** The files of [05-formats.md](05-formats.md), in both directions, and
  byte-identical where the write is deterministic (P05).
- **Named components.** Every name under which Lucene registers a codec, a format, or an
  analysis factory resolves to the same behaviour.
- **Text renderings that users see.** The string form of a query, and the structure and
  wording of a score explanation. Numbers inside an explanation are compared with the
  tolerance of P15.
- **Limits.** The limits of P08.
- **Defaults.** A setting that the caller does not supply has Lucene's default (P25).

The contract excludes:

- The names, signatures, and class hierarchy of Lucene's Java API (D01).
- Java mechanisms: class-path service loading, the module system, serialization,
  finalizers, and system properties. [02-scope.md](02-scope.md#java-mechanisms) names the
  replacement of each.
- Exception class names and message texts, except where a tool or rucene-search matches
  them.
- Thread scheduling, and the order in which concurrent merges complete.
- Memory layout and the heap figures that Lucene reports.
- The desktop interface of Luke and the output format of JMH.

## Releases

Each engine gate from GE1 on produces a tagged pre-release (P18). The following table
places the capabilities.

| Tag | After gate | What works |
|---|---|---|
| 0.2 | GE1 | Indices move between ruscene and Java Lucene in both directions |
| 0.3 | GE2 | Readers that open without loading segments, on indices larger than memory |
| 0.4 | GE3 | Streaming search with results equal to Java's and query speed at parity |
| 0.5 | GE4 | Concurrent indexing, near-real-time readers, durable commits |
| 0.6 | GE5 | Doc-values and points access for analytics |
| 0.7 | GE6 | Vector search with index-compatible HNSW |
| 0.8 | GE7 | Replication hooks |
| 1.0 | G-1.0 | The complete port: every lane closed and every feature verified |

The breadth lanes deliver their crates beside these tags. A lane gate adds the lane's
crates to the next tag.

## Requirements

Each requirement has an identifier that the gates cite. "Limits" means a container limited
to 4 CPUs and 8 GB of memory, in which both ruscene and Java Lucene run. They are the
limits of rucene-search's benchmark method.

### Behaviour and interchange

| ID | Requirement | Source |
|---|---|---|
| R-B1 | Every ledger feature has an oracle whose trace equals the reference's. | D06 |
| R-B2 | For the same index content and the same request, ruscene returns the same documents in the same order, with scores equal within a relative 1e-5. Documents that Java ranks with equal sort keys, or with scores closer than that tolerance, form a group that is compared as a set. | D01, P15 |
| R-B3 | Every analysis component yields the same token stream as the reference on the conformance corpora. | D01 |
| R-I1 | Java `CheckIndex` 10.6.0, run with assertions enabled, finds no problem in any index that ruscene commits. | D06 |
| R-I2 | ruscene opens every index that Java Lucene 10.6.0 writes with its default codec, and returns the same results as Java on it. | D06 |
| R-I3 | ruscene's files are byte-identical to Java's for the deterministic cases of the format suite. | P05 |
| R-I4 | An index that both implementations write in turns stays valid for both. | D06 |
| R-I5 | ruscene reads every index format that Lucene 10.6.0 reads through its `backward-codecs` module. | I02 |

### Scale, speed, and memory

| ID | Requirement | Source |
|---|---|---|
| R-S1 | Search, merge, and commit work on an index that is larger than the memory limit. The gate uses a 20 GB index under a 2 GB limit. | D02, D07. The two sizes are proposed. |
| R-S2 | An open reader holds memory in proportion to the number of segments and fields, not to the number of documents. The one exception is one bit per document for the live documents of a segment that has deletions. An idle empty index with one writer and one reader holds at most 256 KB. | D02, rucene-search G8 |
| R-P1 | On every indexing task, throughput is at least 95% of Java Lucene's under the limits. Where a task measures a duration instead, the duration is at most 105% of Java's. | D07 |
| R-P2 | On every query task, throughput is at least 95% of Java Lucene's under the limits. Where a task measures a duration instead, the duration is at most 105% of Java's. | D07 |
| R-P3 | Peak anonymous memory is at most 50% of Java Lucene's on every task, under the limits. | D07 |

### Writing and safety

| ID | Requirement | Source |
|---|---|---|
| R-C1 | One writer accepts operations from many threads. Readers and searchers are shared across threads. | D02, P14 |
| R-C2 | A reader opened from the writer sees uncommitted changes, and a reader reopens without reloading unchanged segments. | D02 |
| R-C3 | ruscene starts no thread that the caller cannot bound: threads start only in the background components of P14. Merge scheduling and random seeds are injectable. | P14 |
| R-D1 | A commit is atomic and durable. After a crash at any point, the last completed commit opens. | Reference semantics |
| R-D2 | A corrupt or truncated file produces a typed error. It never produces a panic, a hang, or a wrong result. | P13 |
| R-X1 | `unsafe` appears only in the designated modules, and each has a safe fallback. | P09 |
| R-X2 | Every decoder of external bytes has a fuzz target. | P13 |
| R-T1 | ruscene builds on stable Rust for Linux on x86_64 and aarch64. | P11, P12 |

### Extension and downstream

| ID | Requirement | Source |
|---|---|---|
| R-E1 | A user crate can add a query, a scorer, a collector, a similarity, a directory, a codec format, an analyzer component, and a merge policy, with the capabilities listed in [06-engine-requirements.md](06-engine-requirements.md#extension-interfaces). | P20 |
| R-K1 | ruscene passes rucene-search's engine contract suite at every level, L0 to L5. | I03 |

## Release criteria

Version 1.0 ships when all of the following hold:

1. The definition of complete holds.
2. The interchange, differential, durability, and fuzzing campaigns end without a finding.
3. The speed, memory, and scale gates pass on both architectures (R-S1, R-S2, R-P1 to
   R-P3).
4. Every public item without a Lucene counterpart is in the extras register (P21).
5. An index written by every earlier tagged pre-release since 0.2 still opens.

## Constraints and assumptions

- **Reference access.** Oracles need a JDK and the Lucene jars. Both are fetched from
  public sources and are never committed.
- **Licensing.** The port reads Lucene's sources, which are under Apache-2.0. Data files
  keep the notices Lucene ships with them (P16).
- **Naming.** ruscene is a port of Apache Lucene. It is not affiliated with the Apache
  Software Foundation. "Apache Lucene" is a trademark of that foundation.
- **Execution.** A coding agent writes the code. Work packages are sized for one agent
  each and run in parallel inside a milestone (I04).

## Risks

| ID | Risk | Effect | Mitigation |
|---|---|---|---|
| K1 | Names pass for behaviour. | The port looks further along than it is. A type exists, has unit tests, and still differs from Lucene. | The ledger counts only oracle evidence (P04). The baseline reports namesakes separately. |
| K2 | The engine changes under the modules built on it. | Queries, collectors, and suggesters written against the eager engine are rewritten when search becomes streaming. | The extension interfaces freeze early in E3. Breadth packages that depend on them wait for the freeze. |
| K3 | Per-piece tests hide interchange gaps. | Formats pass byte tests while the index cannot be exchanged, as the baseline found. | End-to-end interchange runs from E0 and gates E1. |
| K4 | Behaviour depends on the JDK: break iterators, collators, the regular-expression dialect, Unicode tables, number formatting. | Results differ in ways that only large corpora reveal. | [02-scope.md](02-scope.md#jdk-behaviour) catalogues them. Each gets an oracle. |
| K5 | Wrapped libraries hide large scope: ICU, OpenNLP, Spatial4j, S2, Morfologik. | A lane stalls on rebuilding a library. | Scope is limited to what Lucene calls (O03 to O05). These packages come last in their lanes, except the prefix trees that rucene-search needs (G-03). |
| K6 | Speed parity needs memory mapping and vector instructions. | The no-`unsafe` state of today cannot hold. | `unsafe` is confined to two modules with safe fallbacks (P09). |
| K7 | The coding agent does not follow this specification. | Two plans diverge. | `AGENTS.md`, and a CI check that the ledger and the documents are in step (O12). |
| K8 | Fixtures drift from the reference. | A test passes against an outdated or mistyped trace. | The live oracle job regenerates every trace and compares (D06). |
| K9 | The work is large: 2,060 features against 883,000 lines of Java. | A long tail of unverified features. | Lanes run in parallel. Each gate is useful on its own: Java tools read ruscene's indices from GE1 on, and rucene-search's first engine milestone starts at GE4. |
| K10 | Changing offsets, terms, and writer sharing breaks existing code and tests (O02). | Rework across the crate. | One package, E0-09, makes all three changes before other work starts. |
| K11 | Lucene releases 10.7 or 11 during the port. | Pressure to chase a moving reference. | P17 pins 10.6.0 and defines how a new release is adopted. |
