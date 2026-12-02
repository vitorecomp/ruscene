# Decision log

Status: draft 1, 2026-12-02.

This document records every decision behind the specification, in four groups:

- **Decisions (D)** were taken by the project owner in the specification interview of
  2026-12-02. Changing one requires the owner.
- **Inherited decisions (I)** were taken earlier: in the decision log of rucene-search, or
  by the code and the documents already in this repository.
- **Proposed defaults (P)** were chosen by the specification author to make the documents
  complete. Nobody confirmed them. Each one stands until the owner changes it, except
  where an open point asks the owner to confirm it first.
- **Open points (O)** need an answer from the owner. The column "Blocks" of their table
  names the work packages that must not start before the answer. Where it says
  "Nothing", work follows the proposed answer until the owner decides otherwise.

Other documents cite these identifiers instead of repeating the reasoning.

## Decisions

The following table lists the decisions in the order they were taken.

| ID | Decision | Alternatives rejected | Main consequence |
|---|---|---|---|
| D01 | "Complete port" means **behaviour-complete**. ruscene keeps its current architecture and is extended until every Lucene feature exists and its results match Java Lucene. No class-by-class or method-by-method parity is required. | A faithful port in which every public Lucene type and method has a Rust counterpart with Lucene's own structure; a port that guarantees only file formats and search results | Completeness is counted in features, not in classes. [04-feature-ledger.md](04-feature-ledger.md) defines the features. |
| D02 | **Scale and speed are requirements of ruscene, met inside the current design.** The public API and the module layout stay. The internals become lazy and streaming where a gate needs it: codec readers that read through the `Directory` on demand, document iterators with skipping under the existing query types, a concurrent writer, and reader reopen. Gates judge the result, not class parity. | Two phases with scale and speed gates only in the second; an eager, in-memory engine with a relaxed engine contract in rucene-search | [06-engine-requirements.md](06-engine-requirements.md) lists the capabilities. The gates are in [07-conformance.md](07-conformance.md#gates). |
| D03 | The modules that cannot be ported as they are **all belong to the complete port, each in an adapted form**: `demo` as runnable examples; `test-framework` as test support; `luke` as a command-line index inspector without the desktop interface; `expressions` evaluated by an interpreter instead of compiled to JVM bytecode; the dictionary-backed analyzers with the dictionary data Lucene ships; `spatial-extras` with the parts of Spatial4j and S2 it uses; `analysis-icu`; `analysis-opennlp`; `benchmark` and `benchmark-jmh` as tools. | Leaving any of them out | Nothing is excluded. [02-scope.md](02-scope.md#adapted-modules) states the adapted form of each. |
| D04 | The code is packaged as a **Cargo workspace that mirrors Lucene's modules**. `ruscene` keeps its current module paths. Every other Lucene module becomes its own crate, and the tools become binary crates. Code that is in the single crate today but belongs to another Lucene module moves once and is re-exported, so today's paths keep working. | One crate with Cargo features; two crates that split code from dictionary data | See P01 for a consequence the decision forces. [docs/architecture.md](../docs/architecture.md#workspace) shows the layout. |
| D05 | The remaining work runs **engine first, in the order rucene-search needs it, with breadth in parallel**. The engine lane goes: an index that opens on both sides, lazy readers and streaming search, the concurrent writer and near-real-time readers, doc-values and points access for analytics, vectors, replication hooks. Modules that do not touch the engine run beside it in their own lanes. | Breadth first; interchange first and the internals last; no order in the specification | [08-plan-engine.md](08-plan-engine.md) and [09-plan-breadth.md](09-plan-breadth.md). |
| D06 | A feature is done when **oracles and end-to-end gates** say so. Every feature needs an oracle whose trace equals Java Lucene's, or identical bytes for a file format. The fixtures are checked in, and a CI job reruns the oracles live against the Lucene 10.6.0 jars. Java `CheckIndex` must pass on indices ruscene writes, ruscene must read indices Java writes, and randomized differential runs compare whole search results. Lucene's own tests are a source of cases and are not ported one to one. | Also porting Lucene's test suite; oracles run by hand with a Rust-only CI | [07-conformance.md](07-conformance.md). |
| D07 | Against Java Lucene 10.6.0 on the same machine, ruscene must show **parity on speed and a clear win on memory**. On every engine benchmark task, indexing and query throughput are at least 95% of Java's under the same CPU and memory limits, and memory is at most half of Java's for the same task. An index larger than RAM must work. Speed-ups are stretch goals. | A hard gate of 1.5 times Java's indexing throughput; measuring without a speed gate | [docs/benchmarks.md](../docs/benchmarks.md) defines the tasks and the measurements. |
| D08 | The documents land as in rucene-search: `specs/` with its data and tools, and `docs/` with architecture, design, technical references, best practices, and benchmarks. A short `AGENTS.md` at the root points the coding agent to them. The whole README is rewritten to match. Everything goes into one `docs:` commit on `main`, pushed to `origin/main` after a rebase on whatever was pushed in the meantime. | A `docs/specification` branch; a README that only gains one section | The coding agent, which rewrites the README as it works, finds a different README. See O13. |

## Inherited decisions

The following decisions were taken before the interview. They bind this specification.

| ID | Decision | Source |
|---|---|---|
| I01 | The reference is **Apache Lucene 10.6.0**. | rucene-search D03, and the oracle scripts under `tools/`, which compile against `lucene-core-10.6.0.jar` |
| I02 | ruscene ports **every module of the Lucene repository**, including the modules OpenSearch does not use. | rucene-search D19 |
| I03 | rucene-search starts each of its engine-dependent milestones when ruscene passes the matching **level of its engine contract** (L0 to L5). | rucene-search D02 and its `specs/05-engine-contract.md` |
| I04 | Plans are **swarm-ready and carry no dates**: milestones are broken into work packages one agent can own, and a gate closes each milestone. | rucene-search D18. The owner asked for "the same thing" here. |
| I05 | The licence is **Apache-2.0**. | `LICENSE` and `Cargo.toml` in this repository |
| I06 | The module layout **mirrors Lucene's packages**, so the Rust and Java sources can be read side by side. | `README.md` and `src/lib.rs` at revision `19d6366` |
| I07 | Behaviour is pinned by **oracles**: a Java program that runs real Lucene and a Rust program that must print the same trace. | The 25 oracle scripts in 15 directories under `tools/` at revision `19d6366` |

## Proposed defaults

The following table lists the choices nobody confirmed. Each row states what is proposed
and why.

| ID | Proposed default | Reason |
|---|---|---|
| P01 | The core code moves to a crate named `ruscene-core`. `ruscene` becomes a facade crate that re-creates today's module paths from `ruscene-core` and the module crates. | D04 asks `ruscene` to re-export crates that depend on the core. Cargo forbids that cycle. A facade keeps every path of today working. See O01. |
| P02 | Crates are named `ruscene-<Lucene module>`. Two exceptions: `benchmark-jmh` becomes `ruscene-benchmark-micro`, and `spatial-test-fixtures` joins `ruscene-test-framework`. | One rule that a reader of Lucene can predict. JMH is a Java tool, and the fixtures module holds one class. |
| P03 | The feature ledger is derived from Lucene by rules: concrete types and extension points of behaviour families, components registered by name, and the public operations of 13 hub types. Other types carry no obligation. A file of overrides corrects the rules. | D01 needs a list of "every Lucene feature", and Lucene publishes none. |
| P04 | A ledger row becomes `verified` only through the oracle manifest. A ruscene item with the same name as a Lucene type is recorded as a namesake and counts for nothing. | The probe of 2026-12-02 found formats with passing byte tests inside an index that Java cannot open. Names and partial tests overstate progress. |
| P05 | Index interchange means both directions. ruscene's files are also byte-identical to Java's when the write is deterministic: one thread, fixed segment identifiers, masked timestamps. | I07 and the byte-level tests of the code already pin formats byte for byte. Identity is the strongest check that is cheap to automate. |
| P06 | Character offsets are counted in UTF-16 code units wherever they reach the index or an oracle trace. | Java Lucene counts offsets that way and stores them in postings and term vectors. ruscene counts bytes today, which agrees with Java only for ASCII text. See O02. |
| P07 | Terms are byte strings. | Lucene terms are arbitrary bytes. ruscene holds terms as `String` today, which cannot carry collation keys or binary terms. See O02. |
| P08 | Limits and numeric types follow Lucene: 32-bit document numbers, the same maximum document count, the same maximum term length, the same dimension limits. | An index near a limit must behave the same on both sides. |
| P09 | `unsafe` is allowed only in designated modules: memory mapping and SIMD kernels. Each has a safe fallback and its own tests. | The code has no `unsafe` today. Speed parity with Java (D07) needs memory-mapped reads and vector instructions. |
| P10 | Dependencies come from an allow-list. `ruscene-core` keeps the smallest set. No default feature links C, C++, or JVM code. | The crate has two dependencies today. rucene-search has a 64 MB idle-memory gate. |
| P11 | Gates run on Linux for x86_64 and aarch64. macOS is a development platform. Windows is not gated. | These are the platforms of rucene-search's engine contract. See O07. |
| P12 | The toolchain is stable Rust, edition 2024. | It is what the crate uses, and rucene-search's contract forbids nightly features. |
| P13 | Errors are typed and distinguishable: corruption, format too old, format too new, lock not obtained, already closed, end of input, and I/O failure. Data never causes a panic. | rucene-search must map each case to a different response. |
| P14 | Calls are synchronous. One writer serves many threads. ruscene starts a thread only inside a component whose purpose is background work: the concurrent merge scheduler and the reopen thread. Each bounds its threads by a setting, and the caller can replace it. Everything else runs on the caller's threads or on an executor the caller supplies. Merge scheduling and random seeds are injectable. | rucene-search's contract (G3, G4, G10), Lucene's own design, and deterministic tests. |
| P15 | Scores are equal within a relative 1e-5. Bit-equal scores are not required. Documents with equal sort keys, or with scores closer than that tolerance, are compared as a set. Speed is judged on the median of at least three runs. | The tolerances of rucene-search (its P17), so both projects measure alike. |
| P16 | Dictionaries and other data files come from the Lucene 10.6.0 release artifacts. Their licences are recorded next to them. | The oracles compare against those exact files. See O11. |
| P17 | ruscene stays on Lucene 10.6.0 until its release criteria hold. After that it adopts each Lucene release by rerunning the ledger tool and porting the difference. | A moving reference would invalidate fixtures while the port is incomplete. |
| P18 | Each engine gate from GE1 on produces a tagged 0.x pre-release. Version 1.0 is the complete port. | rucene-search pins ruscene revisions per contract level. |
| P19 | One shared oracle harness replaces the per-area shell scripts. It fetches a pinned JDK and the Lucene jars into `target/`. The existing oracles move to it. | D06 needs every oracle to run in CI. Twenty-five scripts with a hard-coded JDK path cannot. |
| P20 | The extension interfaces are defined by what an extension can do, not by the shape of Lucene's classes: custom queries, scorers, collectors, similarities, directories, codecs, analyzers, and merge policies. | D01 drops class parity. rucene-search still has to plug in its own queries and collectors. |
| P21 | A public ruscene item without a Lucene counterpart is allowed and is listed in an extras register. | The code has such items today, for example `RamDirectory`. |
| P22 | Code that differs from Lucene in a file format or in observable behaviour is corrected. It is not kept as a second variant. | An index must mean the same thing on both sides. Example: the compound file tagged `RusceneCompound`. |
| P23 | Deprecated Lucene APIs are in scope, at the lowest priority inside their work package. | D01 says every feature, and deprecated features still exist in 10.6.0. |
| P24 | A defect that the baseline documents may be fixed at once, ahead of its work package and of any open point. | O01 and O02 block the packages on which the first milestone rests, and the coding agent works continuously. The known defects need no decision: the slices of the file-system directory, and the first interchange blockers. |
| P25 | A setting that the caller does not supply takes Lucene's default: for example compound files for new segments, the tiered merge policy, the concurrent merge scheduler, and an indexing buffer of 16 MB. | Oracles and benchmarks run both sides with their defaults (D06, D07), and a user who comes from Lucene expects them. The baseline differs: a new writer packs no compound files and never merges. |

## Open points

The following table lists what the owner still has to decide.

| ID | Question | Blocks | Proposed answer |
|---|---|---|---|
| O01 | D04 says `ruscene` stays the core crate and also re-exports the module crates. Both cannot hold (P01). Is the facade acceptable? | E0-01, and through it every package that needs the workspace | Yes: `ruscene-core` holds the core, `ruscene` is the facade, and every path of today keeps working. |
| O02 | D02 says the public API stays. Three requirements change it: terms become bytes (P07), offsets become UTF-16 code units (P06), and the writer takes `&self` so that threads can share it (P14). Are these changes accepted? | E0-09, and through it every engine milestone | Yes. Each change is made once, in E0-09, before other work builds on the old shape. |
| O03 | Which approach does `analysis-icu` take: pure Rust (ICU4X plus ported rule engines), or a binding to ICU4C behind a feature? | A-11 | Pure Rust where the oracles pass, and no binding in default features (P10). Decide per component in A-11. |
| O04 | How much of OpenNLP is rebuilt? Lucene uses 18 of its classes: sentence detection, tokenization, part-of-speech tagging, chunking, lemmatization, and name finding. | A-12 | Only model loading and inference for those six tasks. No training. |
| O05 | How much of Spatial4j and S2 is rebuilt? Lucene imports 15 Spatial4j types and 5 S2 types. | G-03 | Only the behaviour reachable through `spatial-extras`. |
| O06 | Are the crates published on crates.io, and under which names? On 2026-12-02 no crate named `ruscene` existed there. | E8-04 | Reserve `ruscene` and `ruscene-core` now. Publish at the first pre-release. |
| O07 | Which support level do macOS and Windows get (P11)? | Nothing | macOS builds and runs unit tests in CI. Windows waits for a user who needs it. |
| O08 | Where do the engine benchmarks run, on which corpora, and with which JVM settings for the reference? | E0-06 | On the workstation that runs rucene-search's bench lab, with the corpora that lab downloads, and with a Java heap of 4 GB, which is half of the memory limit. [docs/benchmarks.md](../docs/benchmarks.md) marks each proposed value. |
| O09 | rucene-search's documents describe ruscene as a skeleton and leave its own O08 (the order of contract levels) open. Should they be updated from this specification? | Nothing | Yes, in a separate commit in that repository. |
| O10 | Which functions does the `luke` command-line tool offer, and under which command names? | T-03 | The functions of Luke's model layer: overview, documents, terms, search, commits, analysis, and index tools. |
| O11 | May the dictionary data be redistributed as Lucene redistributes it (mecab-ipadic, mecab-ko-dic, the SmartCN dictionaries, the Stempel table, the Morfologik dictionaries)? | Nothing. A-07 to A-10 proceed with data loaded from the Lucene release artifacts. Only the embedding of the data in the crates waits. | Yes, with the notices from Lucene's `NOTICE.txt` copied next to the data. |
| O12 | How does the coding agent's own task list relate to the work packages of this specification? Its plan is not in the repository. | Nothing | The work packages replace it. `AGENTS.md` tells the agent where to look. |
| O13 | Who maintains the README after D08? The coding agent rewrote it with most of its merges. | Nothing | The README keeps the structure of D08. `AGENTS.md` asks agents to update only its status section. |
