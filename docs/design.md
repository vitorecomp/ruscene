# Design

Status: draft 1, 2026-12-02. This document explains the specification in
[`specs/`](../specs/README.md). When the two disagree, the specification wins.

## Scope

This document describes the mechanisms behind [architecture.md](architecture.md): how each
part of the engine meets its requirements, and why. Where a mechanism exists today, the
text says so. Everything else describes the target.

The specification fixes behaviour and leaves interfaces to ruscene (D01, P20). The
mechanisms below are therefore guidance for the work packages, except where they cite a
requirement.

## 1. Conventions

### Names

- A module carries the name of the Lucene package it covers, and a crate the name of the
  Lucene module (I06, P02).
- A public item that covers a Lucene feature says so in its documentation, with the
  Lucene name in full. Today's code already writes "Lucene's `IndexWriter.addDocument`"
  in such comments. An alias attribute with the Java name makes the item searchable.
- A ruscene item may differ in shape from the Lucene class it covers (D01). Its
  documentation states the difference.

### Text

- **Terms are bytes.** A term is compared, sorted, and stored as unsigned bytes. Text
  terms are UTF-8, which sorts in code-point order, as Lucene's terms do. APIs that take
  text accept strings and convert.
- **Offsets are UTF-16 code units** wherever they are stored or compared with the
  reference (P06). A tokenizer counts both the byte position, to slice Rust strings, and
  the UTF-16 offset, to store. A helper converts an offset pair back to a byte range for
  highlighting.
- **Numbers print as Java prints them** in explanations and in the text form of queries.
  One formatting function reproduces Java's shortest representation of a float.

### Errors and limits

- One error type with distinct kinds (X-2). Today's `Error` has kinds for I/O, end of
  input, corruption, illegal arguments, and checksum mismatch. The target adds kinds for
  a format that is too old or too new, a lock that cannot be obtained, and use after
  close.
- Library code returns errors and does not panic on data (X-3). The baseline counts 172
  possible panic sites outside tests. Package E0-10 adds the lint that keeps the number
  from growing, and each engine package removes those in its modules.
- Limits are constants with Lucene's values (X-7).

### Determinism

Writers take their identifiers, their clock, and their random seed from the caller's
configuration. With fixed values, two runs write the same bytes (X-6). The byte-identity
tests rely on this.

## 2. Storage

**Today**: a `Directory` trait with file operations, sync, and locking; `FsDirectory` and
`RamDirectory`; checksummed inputs and outputs. A file input shares one operating-system
file position with its clones and slices, and a slice seeks to absolute positions. The
baseline shows the effect: a compound index on disk does not open.

**Target** (CAP-S1 to CAP-S6):

- **Memory mapping** lives in one module, the first of the two places where `unsafe` is
  allowed. The module maps a file read-only and hands out bounds-checked views. Inputs,
  slices, and clones share the mapping through a reference count, so many threads read
  one file without copying.
- **Positional reads** back a second directory that needs no `unsafe`. Every read names
  its position, so an input, its clones, and its slices are independent and safe to use
  from several threads. This directory is the fallback and the reference for the mapped
  one: both must pass the same conformance suite.
- **Read hints** travel from the caller to the directory, as Lucene's `IOContext` does: a
  merge reads sequentially, a query reads at random, a checksum reads once.
- **Locks** use the same kind of operating-system lock that Java Lucene's default lock
  factory takes, so that a Java writer and a ruscene writer exclude each other. Package
  E1-01 proves it with two processes.
- **Fault injection** is not part of the library. The test-support crate wraps any
  directory and fails, truncates, or forgets unsynced writes on demand.

## 3. Formats and the codec framework

**Today**: eleven format modules with readers and writers, a codec trait, and a registry
with one entry.

**Target** (CAP-F1 to CAP-F5):

- **A registry of names.** A segment names its codec, and each field names its postings,
  doc-values, and vector format. The registry maps each name to a constructor. A crate
  registers the formats it brings, and the facade registers all of them. An unknown name
  is a typed error that says which crate provides the format.
- **Per-field files.** Fields are grouped by format and suffix. Each group writes its
  files under the name `<segment>_<format>_<suffix>`, and each field records the two
  values as attributes. This is the first interchange blocker of the baseline.
- **One format, three artefacts.** A format has a writer, a reader, and an oracle that
  compares its files with Java's.
- **Lazy readers.** A format reader reads its metadata file when it opens, and keeps
  slices of its data files. It decodes a block when a caller reaches it.
- **Compression.** Stored fields use LZ4 in the fast mode and DEFLATE in the compact mode.
  Term vectors always use LZ4. The LZ4 writer must reproduce Lucene's output byte for
  byte, so it is a port of Lucene's own LZ4. A DEFLATE stream from another encoder is
  valid for Java but not identical. The format suite therefore compares the stored-fields
  files of the compact mode by the documents they decode to
  ([specs/05-formats.md](../specs/05-formats.md#byte-identity)).
- **Maps in hash order.** Where Java writes a map in the iteration order of a hash map,
  ruscene writes it in sorted order. Java reads any order. The format suite compares such
  maps as sets.

## 4. Documents and analysis

**Today**: a `Document` of `Field`s built by constructor functions; a `Token` with term,
position, offsets, position length, payload, type, and keyword flag; analyzers,
tokenizers, and filters as traits.

**Target**:

- **Field kinds.** Every field kind of the ledger maps to the index structures Lucene
  writes for it. The document API of today stays.
- **The token model** carries every attribute of the ledger's `token-attribute` family,
  including flags and term frequency. Token graphs are expressed by position length, as
  today.
- **A registry of analysis names.** Lucene builds analysis chains from names and string
  arguments. ruscene needs the same, because rucene-search receives analysis settings as
  names. Each component registers a constructor that takes Lucene's argument names.
- **Reuse.** An analyzer is shared among threads. A thread keeps its own chain and resets
  it for each field value.
- **Generated tokenizers.** Lucene generates five tokenizers with JFlex. ruscene ports
  their behaviour, either by translating the tables or by implementing the rules, and
  proves it on corpora. The repository already translates the Snowball stemmers
  mechanically, and the same approach fits large, regular generated code.
- **Dictionaries** are loaded on first use from data that the crate embeds or that the
  user supplies. Their readers work on mapped bytes.

## 5. Writing

**Today**: one buffer for one thread, written at commit; deletes buffered with a
generation rule; merges that rebuild a segment in memory.

**Target** (CAP-W1 to CAP-W9):

- **Per-thread buffers.** An indexing thread takes a free buffer, adds its document, and
  returns the buffer. A buffer is a segment in progress: postings in a hash of byte
  blocks, and stored fields, term vectors, points, and doc values in their writers.
- **Flushing.** A controller tracks the memory of all buffers. Above the limit it flushes
  the largest buffer to a segment. If flushing falls behind, it stalls new documents
  instead of growing.
- **Deletes.** A delete applies to the documents that were added before it. Today's rule
  for one buffer generalizes: operations get a sequence number, and each buffer applies
  the deletes that precede its documents.
- **Commit in two phases.** The first phase flushes, writes the new commit point under a
  pending name, and syncs every file. The second phase renames it and syncs the
  directory. A crash before the rename leaves the previous commit intact (R-D1).
- **File lifetime.** A reference count per file keeps files alive while a commit, a
  snapshot, or a reader uses them. The deletion policy decides which commits stay.
- **Streaming merges.** A merge walks the terms of its sources in order and writes
  postings as it goes. It maps old document numbers to new ones through a compact map.
  Its memory depends on the number of sources, not on their size.
- **Scheduling.** The merge policy picks merges, and a scheduler runs them. The concurrent
  scheduler owns a bounded set of threads, as Lucene's does, and it is the default (P25).
  The serial scheduler runs a merge on the calling thread and makes tests deterministic.
  A caller can supply a scheduler of its own (P14).
- **Near-real-time readers.** The writer hands out a reader over its flushed segments and
  current deletes, without a commit.

## 6. Reading

**Today**: a reader decodes each segment into memory.

**Target** (CAP-R1 to CAP-R11):

- **Segment cores.** Opening a segment opens its format readers, which read metadata
  only. The core is shared: reopening a reader reuses the cores of unchanged segments.
- **Leaves.** A reader is a list of leaves, each with a document base. Search runs per
  leaf.
- **Live documents** and doc-values updates belong to a commit generation, so they sit
  beside the core, not inside it.
- **Iterators, not collections.** Terms, postings, and doc values are cursors. The
  methods of today that return whole collections stay as conveniences that drain a
  cursor.
- **Close notifications.** A cache that stores data per segment registers for the moment
  the segment closes. The query cache and rucene-search's ordinal maps need this.

## 7. Searching

**Today**: `Query::matches` returns every matching document with its score.

**Target** (CAP-Q1 to CAP-Q10). The module comment of today's `query.rs` already names
the direction: a scorer interface replaces the eager one without changing the query
types.

- **Matchers.** For each leaf, a query builds a matcher: a cursor over matching documents
  in order, with `next` and `advance`, and an estimate of its cost. A matcher may match
  in two phases: a cheap approximation, then a confirmation. Phrase queries work this
  way.
- **Lazy scores.** A matcher computes a score only when the collector asks. It also
  reports the highest score any document in a range could reach.
- **Pruning.** The collector of the best k documents tells the matcher the lowest score
  that could still enter the result. The matcher then skips whole blocks whose bound is
  lower. This is what makes top-k search cheap, and it is where speed parity is decided.
- **Boolean matching.** Conjunctions advance their cheapest clause first. Disjunctions
  merge their clauses with a heap. Both propagate score bounds.
- **Collectors.** A collector receives matches per leaf, says whether it needs scores,
  and may stop a leaf early. Counting, sorting, grouping, faceting, and rucene-search's
  aggregations are collectors.
- **Sorting.** A comparator reads the sort values of a leaf from doc values. When the
  index is sorted the same way, the collector stops a leaf after k documents.
- **Text forms.** A query prints as Lucene prints it and compares by value, because
  caches and explain output depend on both.
- **The eager form stays** as a convenience that drains a matcher.

## 8. Utility structures

The utilities carry most of the byte-level detail. Each has an oracle of its own, because
every format above it inherits its mistakes. Package E1-06 owns these oracles, except
where the table names another package.

| Structure | What must equal the reference |
|---|---|
| Packed integers, block packing, group-varint, the frame-of-reference coders | The encoded bytes |
| FSTs | The compiled bytes, because suggesters and dictionaries store them |
| Automata | The accepted language, the determinization limit, and the Levenshtein tables |
| Point trees (package E1-05) | The tree shape and the leaf encoding |
| LZ4 | The compressed bytes |
| Bit sets and document-set encodings | The encoded bytes of sparse and dense sets |
| HNSW graphs (package E6-02) | The neighbours of every node, for a deterministic build |

## 9. Vectors

- **Files first.** Package E6-01 writes the vector files under Lucene's per-field names
  before any search work, so that the interchange suite covers them early.
- **Deterministic graphs.** For a fixed insertion order and the same scalar distance
  kernel on both sides, ruscene builds the graph Java builds. "The same kernel" is
  literal, because a floating-point sum depends on the order of its operations. Lucene's
  default kernel, `DefaultVectorUtilSupport`, sums in four accumulators and uses fused
  multiply-add when the system property `lucene.useScalarFMA` allows it. ruscene's
  reference kernel repeats that order, and the comparison fixes the property on the Java
  side. With vector instructions the order differs, so graphs are then compared by
  recall, not by bytes.
- **Kernels.** Distances are computed in one module, the second place where `unsafe` is
  allowed. A scalar kernel is the fallback and the reference. A SIMD kernel must agree
  with it within the tolerance of P15.
- **Scoring on mapped data.** A kernel reads vectors straight from the mapped file.

## 10. Modules above the engine

A module crate uses the engine through three mechanisms:

- **Registries**: it registers the analysis components and the formats it brings.
- **Extension interfaces**: its queries build matchers, and its collectors collect, as
  user code does. The
  [extension interfaces](../specs/06-engine-requirements.md#extension-interfaces) of the
  specification state what they can do.
- **Public readers**: highlighting, suggesting, and faceting read terms, postings, and
  doc values through the lazy cursors.

A module does not reach into the engine's private parts. If it needs something that is
not public, the need is an engine requirement.

## 11. The oracle harness

**Today**: 25 shell scripts, each with its own Java program and a hard-coded JDK path.

**Target** (P19):

- **One fetch step** downloads the pinned JDK and the Lucene jars into `target/`.
- **One runner** compiles the Java side of an oracle, runs both sides on the same cases,
  and compares the traces.
- **The manifest** names, for each oracle, the ledger rows it verifies and the Lucene
  test classes its cases come from.
- **Fixtures** are the Java traces. `cargo test` compares ruscene with the fixture. The
  live job compares the fixture with a fresh Java run.

## 12. Open design questions

The following questions are open. Each is decided inside the work package named.

| Question | Decided in |
|---|---|
| Which interface shape do matchers and collectors take, so that pruning costs nothing when unused? | E3-01 |
| How does a format register itself across crates without link-time tricks? | E1-02 |
| Which operating-system lock matches Java's on every gated platform? | E1-01 |
| How are the JFlex tokenizers ported: translated tables or hand-written rules? | A-01 |
| Which crate provides DEFLATE, and does the compact mode need a specific compression level to stay within the speed gate? | E1-04 |
| How far can safe code go before the SIMD module is needed for the speed gate? | E6-05, E3-08 |
| Which regular-expression engine reproduces the Java dialect that the pattern components need? | A-02 |
| How are Java's sentence and word break rules reproduced for highlighting? | Q-03 |
