# Plan for the engine lane

Status: draft 1, 2026-12-02.

This plan turns [06-engine-requirements.md](06-engine-requirements.md) into milestones and
work packages for the engine: the `core` module of Lucene. It carries no dates (I04). The
order is the one D05 fixes. [09-plan-breadth.md](09-plan-breadth.md) covers the other
modules.

## Summary

The engine lane has nine milestones:

1. **E0 Foundations** builds the workspace, the harnesses, and the conventions. It adds
   no feature.
2. **E1 Interchangeable index** makes indices move between ruscene and Java Lucene.
3. **E2 Lazy readers** stops loading segments into memory.
4. **E3 Streaming search** replaces eager matching by iterators, collectors, and pruning.
5. **E4 Concurrent writer** adds concurrent indexing, durable commits, streaming merges,
   and near-real-time readers.
6. **E5 Analytics access** gives aggregations fast access to values and counts.
7. **E6 Vectors** adds vector search with index-compatible files.
8. **E7 Replication hooks** adds what a cluster needs to copy segments.
9. **E8 Completion** closes the ledger and ships 1.0.

E3 and E4 run side by side after E2. E5 and E6 follow E3. E7 follows E4.

```mermaid
flowchart LR
    E0["E0 Foundations"] --> E1["E1 Interchangeable index"]
    E1 --> E2["E2 Lazy readers"]
    E2 --> E3["E3 Streaming search"]
    E2 --> E4["E4 Concurrent writer"]
    E3 --> E5["E5 Analytics access"]
    E3 --> E6["E6 Vectors"]
    E4 --> E7["E7 Replication hooks"]
    E5 --> E8["E8 Completion"]
    E6 --> E8
    E7 --> E8
    E0 -.-> B["Breadth lanes A, Q, G, C, T"]
    B -.-> E8
```

## How to read this plan

### Work packages

A work package is a unit that one agent owns from interface to verified features. Each
row of a milestone table has the following fields:

| Field | Meaning |
|---|---|
| ID | A stable identifier. The ledger assigns every Lucene type and feature to one. |
| Package | What the package delivers. |
| Owns | The crates or modules that the package changes. Where packages that run at the same time name the same module, the interface freeze of the milestone assigns each file to one of them. |
| Needs | What must be settled before the package starts: a package that is done, a gate that has passed, or an open point that the owner has answered. Where a cell names a part of the package, only that part waits. |
| Proves | The evidence that closes the package. |

The ledger tells a package what it covers: filter
[`data/feature-ledger.tsv`](data/feature-ledger.tsv) by `package_id`. The table at the end
of this document counts those rows.

The "Needs" line of a milestone states what the milestone as a whole waits for. A package
whose own "Needs" cell asks for less may start earlier.

### Definition of done

A package is done when all of the following hold:

1. Every ledger row of the package is verified: an oracle in the manifest covers it and
   is green in the live job. A row that cannot be verified has a registered deviation.
2. The interchange suite and the differential suite do not regress.
3. Every new decoder of external bytes has a fuzz target.
4. `unsafe` and dependencies stay inside their allow-lists (P09, P10).
5. Every new public item without a Lucene counterpart is in the extras register (P21).
6. The ledger data is regenerated, and the status section of the README is updated.

### Rules for parallel work

- **Interface freeze.** A milestone starts by merging the interfaces between its packages.
  Packages then run in parallel against them. Package E3-07 freezes the interfaces that
  the breadth lanes build on.
- **Ownership.** Two packages never change the same file at the same time. The interface
  freeze assigns the files of a module that several packages share.
- **No shortcut through names.** A package does not close because types with Lucene's
  names exist (P04).
- **Gates.** A milestone closes on its gate from
  [07-conformance.md](07-conformance.md#gates), not on its packages being merged.
- **Known defects first** (P24). A defect that the baseline documents may be fixed at any
  time, ahead of its package and of any open point: the slices of the file-system directory,
  and the interchange blockers listed in
  [05-formats.md](05-formats.md#baseline-and-first-steps). Each fix comes with a test that
  fails without it, and the interchange probe shows the effect.

## E0: Foundations

- **Goal**: everything later milestones need in order to prove their work, and the three
  convention changes that would be expensive later.
- **Needs**: O01 and O02 answered. The bench lab (E0-06) also needs O08.
- **Gate**: GE0.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E0-01 | Workspace. `ruscene-core`, the facade `ruscene`, and one crate for each Lucene module that already has code: `analysis-common`, `analysis-phonetic`, `suggest`, `queries`, `queryparser`, `highlighter`, `facet`, `join`, `grouping`. Code moves. Behaviour does not change. | The repository layout | O01 | Every test of the baseline passes. Today's import paths compile unchanged through the facade. |
| E0-02 | Oracle harness: one fetch script for the reference kit, the trace format, the manifest, the fixture check, and the move of the 25 existing oracle scripts into it | `ruscene-oracle`, `tools/` | E0-01 | One command runs every existing oracle against the jars. Each has a manifest row. |
| E0-03 | CI tiers: commit, push, and nightly, on x86_64 and aarch64 | The CI configuration | E0-02 | The tiers of [07-conformance.md](07-conformance.md#continuous-integration-tiers) run. |
| E0-04 | Interchange harness: writers for the matrix on both sides, the Java `CheckIndex` runner, the reverse reader, alternating writers, and a loader for Lucene's old-format indices | `conformance/interchange` | E0-02 | The harness reports every cell. It reproduces the failures of the baseline. |
| E0-05 | Differential harness: seeded scenario generator, Java runner, comparison with tolerances, shrinking | `conformance/differential` | E0-02 | The comparison passes when Java is compared with itself over 1,000 seeds. |
| E0-06 | Bench lab: the engine benchmark tasks, a Java Lucene runner under limits, memory measurement, and the report format | `bench` | E0-02, O08 | A Java baseline is recorded for every task of [docs/benchmarks.md](../docs/benchmarks.md). |
| E0-07 | Ledger in CI: the check for stale data, the overrides file, and the link from the oracle manifest and the deviation register to the states `verified` and `deviation`. Audit of the existing code: which ledger rows each existing oracle covers, which abstract types are real extension points, and the first extras register. | `specs/tools`, `conformance/` | E0-02 | CI fails on stale ledger data. Every existing oracle is mapped to its rows, and the ledger shows those rows as verified. |
| E0-08 | Test support, part 1: the fault-injecting directory, the directory conformance suite, the seeded test harness, and random data sources | `ruscene-test-framework` | E0-01 | The in-memory directory passes the suite. The suite reports the slice defect of the file-system directory, and passes on that directory once the defect is fixed (P24). The crash simulation loses unsynced data as specified. |
| E0-09 | Conventions: terms as bytes, offsets as UTF-16 code units, a writer with shared access, the error kinds, and the limits (P06, P07, P08, P13, P14) | Every library crate | E0-01, O02 | Every test passes. The existing oracles pass with text outside the Basic Multilingual Plane added to their cases. |
| E0-10 | Policy checks and fuzzing: the dependency allow-list, the `unsafe` allow-list, a lint against panics in library code, a lint that allows thread creation only in the background components of P14, and a fuzzing harness with a target for each existing decoder | The policy checks, the fuzz targets | E0-03 | The checks run in the commit tier (R-X1, R-C3). The fuzz targets run in the nightly tier (R-X2). |

## E1: Interchangeable index

- **Goal**: an index that ruscene writes opens in Java Lucene, and the reverse (R-I1 to
  R-I4).
- **Needs**: GE0.
- **Gate**: GE1. Tag 0.2.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E1-01 | Storage: memory-mapped and positional-read directories, slices and clones, read hints, wrapping directories, lock factories, rate limiting (CAP-S1 to CAP-S6) | `core`: `store` | E0-08 | The directory conformance suite. A Java process and a ruscene process exclude each other on `write.lock`. |
| E1-02 | Codec framework: registries by name, per-field formats with Lucene's file names, segment info with diagnostics and attributes, field infos, live documents, the compound format, the commit point (CAP-F2 to CAP-F4) | `core`: `codecs`, `index` | GE0 | Java opens the segments of the probe as far as names, compound files, and segment attributes are concerned: the first failure that the probe reports, if any, lies inside a format of E1-03 to E1-05. Byte identity of the commit point, the segment info, and the field infos. |
| E1-03 | Postings and the terms dictionary end to end, for every index option (CAP-F1) | `core`: `codecs` | E1-02 | Format suite and interchange cells for index options |
| E1-04 | Stored fields in both compression modes, and term vectors (CAP-F1, CAP-F3) | `core`: `codecs` | E1-02 | Format suite and interchange cells for stored fields and term vectors |
| E1-05 | Norms, doc values of all five types with the skip index, and points in one and several dimensions (CAP-F1) | `core`: `codecs`, `util/bkd` | E1-02 | Format suite and interchange cells for doc values and points |
| E1-06 | Utility structures, audited against the reference: packed integers, FSTs, automata, bit sets, sorters, compression | `core`: `util` | GE0 | Oracles for each structure, including the bytes of compiled FSTs |
| E1-07 | Document model: every field kind produces the index structures Lucene produces | `core`: `document` | E1-03 to E1-05 | The `field` recipe for every field kind |
| E1-08 | Index checker with Lucene's checks and report sections (CAP-F5). E4-06 and E6-01 add the sections for index sorting and for vectors. | `core`: `index` | E1-02 to E1-05 | The checker agrees with Java `CheckIndex` on valid and on corrupted indices. |
| E1-09 | Interchange gate: run parts 1 to 3 of the suite and the format suite, and remove what remains | `conformance/interchange` | E1-01 to E1-08 | Gate GE1 |

## E2: Lazy readers

- **Goal**: a reader opens from metadata and reads data on demand (CAP-R1 to CAP-R11).
- **Needs**: GE1.
- **Gate**: GE2. Tag 0.3.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E2-01 | Reader core: open from metadata, segments as leaves, live documents, lifetime, close notifications, memory accounting (CAP-R1, CAP-R2, CAP-R10, CAP-R11) | `core`: `index` | GE1 | R-S2. Reader operations of the ledger. |
| E2-02 | Terms and postings access: seek, iterate, intersect, skip, positions, offsets, payloads, score bounds (CAP-R3, CAP-R4) | `core`: `index`, `codecs` | E2-01 | Read-back equality with Java on Java-written indices |
| E2-03 | Stored fields and term vectors per document, with field selection (CAP-R5, CAP-R6) | `core`: `index`, `codecs` | E2-01 | Same |
| E2-04 | Doc values, norms, and points access (CAP-R7, CAP-R8, CAP-R9) | `core`: `index`, `codecs` | E2-01 | Same |
| E2-05 | Consumers move to lazy access: search, suggesters, highlighting, merging, and every module that read whole collections. The collecting helpers stay as conveniences. | The consuming modules | E2-02 to E2-04 | No module loads a whole segment. All baseline tests pass. |
| E2-06 | Scale gate, read part: build the 20 GB index and measure open, idle memory, and queries | `bench` | E2-05 | The open and query steps of the scale gate |

## E3: Streaming search

- **Goal**: search costs what the request needs (CAP-Q1 to CAP-Q10), with results equal
  to Java's.
- **Needs**: GE2.
- **Gate**: GE3. Tag 0.4.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E3-01 | Matching core and searcher: iterators that skip, two-phase matching, lazy scoring, execution per segment, parallel slices, time limits (CAP-Q1, CAP-Q5) | `core`: `search` | GE2 | The interfaces that the other E3 packages build on. Searcher operations of the ledger. |
| E3-02 | Scoring: every similarity, boolean scoring with pruning, explanations, external statistics (CAP-Q2, CAP-Q7, CAP-Q8) | `core`: `search` | E3-01 | The `query` recipe for scoring queries. Explanations equal Java's in structure and wording, and in numbers within the tolerance of P15. |
| E3-03 | Term-level and multi-term queries on the iterator model, rewrite methods, equality and text forms (CAP-Q6, CAP-Q10) | `core`: `search` | E3-01 | The `query` recipe for each query |
| E3-04 | Point queries and doc-values queries | `core`: `search`, `document` | E3-01, E2-04 | Same |
| E3-05 | Collectors and sorting: top documents, search-after, hit-count thresholds, early termination, comparators (CAP-Q3, CAP-Q4) | `core`: `search` | E3-01 | The `collector` recipe |
| E3-06 | Query cache with its policy (CAP-Q9) | `core`: `search` | E3-01 | Cached and uncached results are equal. The cache respects its memory bound. |
| E3-07 | Extension interfaces, frozen: query, collector, similarity, value source. An example crate outside the workspace implements each, with a Java twin for the oracle (R-E1). | `core`: `search` | E3-01, E3-05 | The example crate passes in CI, and its traces equal those of the Java twins. Breadth packages may start. |
| E3-08 | Search gate: the differential campaign and the query speed tasks | `conformance`, `bench` | E3-02 to E3-07 | Gate GE3 |

## E4: Concurrent writer

- **Goal**: many threads index at once, commits are durable, merges stream, and readers
  follow the writer (CAP-W1 to CAP-W9).
- **Needs**: GE2. E4 runs beside E3.
- **Gate**: GE4. Tag 0.5.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E4-01 | Document pipeline: concurrent adds with per-thread buffers, flush by memory and by count, memory accounting, block adds, and the writer configuration with Lucene's defaults (CAP-W1, CAP-W2, CAP-W8, P25) | `core`: `index` | GE2 | The writer operations that the ledger assigns to the package. The concurrency model test. |
| E4-02 | Deletes and updates: by term, by query, atomic replace, doc-values updates, soft deletes (CAP-W3) | `core`: `index` | E4-01 | Scenario oracles with deletes and updates. Interchange cells with doc-values updates. |
| E4-03 | Commit protocol: two phases, user data, rollback, deletion policies, snapshots, file reference counts (CAP-W4, CAP-W9) | `core`: `index` | E4-01 | The crash-safety test on ruscene and on Java |
| E4-04 | Merging: every merge policy and scheduler, forced merges, streaming merges, throttling, abort (CAP-W5) | `core`: `index` | E4-01, GE2 | Deterministic policies choose the merges Java chooses. Merge memory stays bounded. |
| E4-05 | Near-real-time readers, reopen with shared segments, reader and searcher managers (CAP-W6) | `core`: `index`, `search` | E4-01, E2-01 | Scenario oracles for visibility after each operation |
| E4-06 | Index maintenance: add indices, index sorting at flush and merge, and the sort section of the index checker (CAP-W7) | `core`: `index` | E4-04 | Interchange cells for sorted indices and added indices |
| E4-07 | Writer gate: the durability and concurrency campaigns, the indexing speed tasks, and the merge and commit steps of the scale gate | `conformance`, `bench` | E4-01 to E4-06 | Gate GE4 |

## E5: Analytics access

- **Goal**: aggregations in rucene-search can read values and count without visiting every
  document (CAP-A1 to CAP-A5).
- **Needs**: GE3.
- **Gate**: GE5. Tag 0.6.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E5-01 | Ordinals, index-wide ordinal maps with memory accounting, and the doc-values skip index (CAP-A1, CAP-A4) | `core`: `index` | E2-04 | Ordinal maps equal Java's. Skipped ranges give the same results. |
| E5-02 | Counting and extremes through the point tree (CAP-A2) | `core`: `index` | E2-04 | Counts and extremes equal Java's. |
| E5-03 | Geographic and Cartesian fields and their queries as streaming queries, and distance sorting (CAP-A5) | `core`: `document`, `geo` | E3-04 | The existing geometry and field oracles, on the streaming engine |
| E5-04 | Bulk collection of matches (CAP-A3) | `core`: `search` | E3-05 | Bulk and one-by-one collection are equal. |
| E5-05 | Analytics gate | `conformance`, `bench` | E5-01 to E5-04 | Gate GE5 |

## E6: Vectors

- **Goal**: vector search with indices that Java Lucene reads (CAP-V1 to CAP-V4, CAP-V6,
  and CAP-V7). Lane package Q-14 delivers CAP-V5.
- **Needs**: GE3.
- **Gate**: GE6. Tag 0.7.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E6-01 | Vector fields, access to vector values, reading and writing the flat vector files, reading the graph files, and the vector section of the index checker (CAP-V1) | `core`: `codecs`, `document`, `index` | GE2 | ruscene reads the vectors and the graphs of Java-written indices. Byte identity of the flat vector files. |
| E6-02 | Graph build and merge, deterministic for a fixed input, and writing the graph files (CAP-V2) | `core`: `util/hnsw`, `codecs` | E6-01 | Interchange cells with vectors in both directions. Byte identity of the graph file in the deterministic case, with the same scalar distance kernel on both sides. |
| E6-03 | Quantized formats and rescoring (CAP-V6) | `core`: `codecs`, `util` | E6-01 | Interchange cells with quantized vectors |
| E6-04 | Vector queries and collectors: top k under a filter, thresholds, early termination (CAP-V3, CAP-V4) | `core`: `search` | E3-07, E6-02 | Results and recall equal Java's. |
| E6-05 | SIMD kernels and scoring on mapped data, with a scalar fallback (CAP-V7) | `core`: the SIMD module | E6-04 | Kernel results equal the fallback within the tolerance of P15. The vector speed tasks. |
| E6-06 | Vector gate | `conformance`, `bench` | E6-01 to E6-05 | Gate GE6 |

## E7: Replication hooks

- **Goal**: what rucene-search's cluster release needs (CAP-P1 to CAP-P6).
- **Needs**: GE4.
- **Gate**: GE7. Tag 0.8.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E7-01 | Segment-set transfer: serialize, rebuild, and list files with lengths and checksums (CAP-P1, CAP-P3) | `core`: `index` | GE4 | A segment set survives the round trip. |
| E7-02 | Reader from a supplied segment set, file retention, writer continuation, and persisting a received set (CAP-P2, CAP-P4, CAP-P5, CAP-P6) | `core`: `index` | E7-01 | A copy of an index serves searches and then accepts writes. |
| E7-03 | Replication gate: rucene-search's level L5 suite, and the task `segment-copy` | `conformance`, `bench` | E7-02 | Gate GE7 |

## E8: Completion

- **Goal**: every release criterion holds.
- **Needs**: GE5, GE6, GE7, and the lane gates GA, GQ, GG, GC, and GT.
- **Gate**: G-1.0. Tag 1.0.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| E8-01 | Ledger burn-down: every row is verified or has a deviation | The owning crates | GE5, GE6, GE7, and the lane gates | The definition of complete |
| E8-02 | Campaigns on both architectures: interchange, differential, durability, fuzzing, scale, speed, and memory | `conformance`, `bench` | GE5, GE6, GE7, and the lane gates | Release criteria 2 and 3 |
| E8-03 | Format stability: indices of every tagged pre-release still open | `conformance/interchange` | GE5, GE6, GE7, and the lane gates | Release criterion 5 |
| E8-04 | Release: published crates, user documentation, and a review of the extras and deviation registers | The workspace | E8-01 to E8-03, O06 | Release criterion 4 |

## What the packages cover

The following table counts, per package, the Lucene types the ledger tool assigns to it,
their size, the ledger rows of the package, and how many rows have a namesake. A type
belongs to one package. An operation of a hub type belongs to the package that delivers
the capability behind it, which can differ from the package of the type. The operations of
`IndexWriter`, for example, are spread over E4-01 to E4-06 and E7-02.

Two kinds of package have no rows:

- Packages that are harnesses or gates.
- Packages that deliver a capability without a public Lucene type of their own, such as
  E5-02 and E5-04. The column "Proves" states their evidence.

<!-- generated:revision:begin -->
The generated tables and the data files describe ruscene at revision `19d6366` and
Lucene 10.6.0.
<!-- generated:revision:end -->

<!-- generated:packages-engine:begin -->
| Package | Lucene types | Lucene lines | Features | With a namesake |
|---|---:|---:|---:|---:|
| E1-01 | 58 | 8,604 | 42 | 19 (45%) |
| E1-02 | 34 | 8,425 | 25 | 8 (32%) |
| E1-03 | 31 | 11,160 | 4 | 0 (0%) |
| E1-04 | 22 | 6,465 | 6 | 0 (0%) |
| E1-05 | 35 | 14,451 | 8 | 0 (0%) |
| E1-06 | 265 | 63,345 | 33 | 13 (39%) |
| E1-07 | 49 | 10,081 | 67 | 21 (31%) |
| E1-08 | 1 | 4,734 | 21 | 0 (0%) |
| E2-01 | 26 | 7,477 | 40 | 5 (12%) |
| E2-02 | 23 | 3,715 | 20 | 5 (25%) |
| E2-03 | 7 | 955 | 5 | 0 (0%) |
| E2-04 | 25 | 3,201 | 14 | 2 (14%) |
| E3-01 | 48 | 7,411 | 26 | 4 (15%) |
| E3-02 | 96 | 15,340 | 63 | 51 (81%) |
| E3-03 | 42 | 9,882 | 28 | 17 (61%) |
| E3-04 | 19 | 5,786 | 7 | 5 (71%) |
| E3-05 | 51 | 9,387 | 46 | 12 (26%) |
| E3-06 | 6 | 1,434 | 13 | 0 (0%) |
| E4-01 | 55 | 21,883 | 59 | 3 (5%) |
| E4-02 | 13 | 5,078 | 20 | 4 (20%) |
| E4-03 | 10 | 1,767 | 26 | 7 (27%) |
| E4-04 | 20 | 6,829 | 66 | 7 (11%) |
| E4-05 | 9 | 2,553 | 14 | 0 (0%) |
| E4-06 | 9 | 3,155 | 12 | 2 (17%) |
| E5-01 | 3 | 1,603 | 4 | 0 (0%) |
| E5-03 | 31 | 8,337 | 13 | 5 (38%) |
| E6-01 | 35 | 7,820 | 19 | 2 (11%) |
| E6-02 | 28 | 5,773 | 1 | 0 (0%) |
| E6-03 | 16 | 5,470 | 5 | 0 (0%) |
| E6-04 | 25 | 4,260 | 17 | 4 (24%) |
| E6-05 | 11 | 1,893 | 0 | - |
| E7-02 | 0 | 0 | 5 | 0 (0%) |
<!-- generated:packages-engine:end -->

The assignment is by rule, in `package_for` and `OPERATION_PACKAGES` of the ledger tool.
The gates rely on it. A row must never sit in a package that closes before the capability
behind the row exists. An owner who finds such a row corrects the rule and regenerates the
data.

## What can delay this plan

| Cause | Effect | Response |
|---|---|---|
| O01 or O02 stays open | E0-01 and E0-09 cannot start, and everything waits behind them | Decide both first. Until then the known defects can be fixed (P24). |
| The coding agent keeps adding features on the eager engine | More code to migrate in E2-05 and E3 | Breadth packages that define queries or collectors wait for E3-07. |
| An interchange blocker hides behind the known ones | E1 takes longer than its package list suggests | The probe runs on every push, so each blocker shows as soon as the previous one is gone. |
| Speed parity fails late | Rework in the hot paths | The bench lab exists from E0, and every engine gate from GE3 on has speed tasks. |
| A gate task needs a breadth module | The gate waits for another lane | The packages rucene-search needs have priority in their lanes ([06-engine-requirements.md](06-engine-requirements.md#rucene-search-levels)). |
