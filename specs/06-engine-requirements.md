# Engine requirements

Status: draft 1, 2026-12-02.

This document states what the engine of ruscene must be able to do. It implements D02:
the public API and the module layout stay, and the internals become lazy, streaming, and
concurrent where a gate needs it.

Requirements are written as **capabilities**: what a caller can do and what it costs. They
are not written as classes. Lucene's class names appear only to say which behaviour is
meant (D01).

## Summary

- The engine has eight capability groups. Each closes with one gate of the engine lane.
- The groups are ordered as D05 fixes: storage and formats, lazy reading, streaming
  search, concurrent writing, analytics access, vectors, replication.
- rucene-search's engine contract has six levels. The section
  [rucene-search levels](#rucene-search-levels) says at which gate each level passes.
- A user crate must be able to extend the engine. The section
  [Extension interfaces](#extension-interfaces) says how far.

## Principles

1. **Cost follows the request, not the index.** Opening a reader, running a top-10 query,
   or fetching one document must not cost time or memory in proportion to the number of
   documents.
2. **Data stays in files.** Index data is read through the `Directory` when it is needed.
   The page cache holds it, not the heap.
3. **The API changes only for a reason.** A signature changes when a requirement cannot be
   met otherwise. O02 lists the three changes known today.
4. **Every capability has a measurement.** A gate checks each group with oracles,
   interchange tests, and the scale and speed tasks of
   [docs/benchmarks.md](../docs/benchmarks.md).

## Storage

Gate GE1. Baseline: `FsDirectory` and `RamDirectory` exist. No memory-mapped directory
exists.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-S1 | List, open, create, rename, and delete files; create temporary files; sync files and directory metadata | `Directory` |
| CAP-S2 | A memory-mapped directory as the default on 64-bit systems, a positional-read directory, and an in-memory directory | `MMapDirectory`, `NIOFSDirectory`, `ByteBuffersDirectory` |
| CAP-S3 | Inputs with random access, slices, and clones that many threads use at once; read hints for merges, one-time reads, and random access; preloading | `IndexInput`, `RandomAccessInput`, `IOContext`, `ReadAdvice` |
| CAP-S4 | Checksummed reading and writing, and verification of headers and footers | `ChecksumIndexInput`, `CodecUtil` |
| CAP-S5 | Directories that wrap another one: filtering, file tracking, caching of small new files, switching by extension, rate limiting, lock validation | `FilterDirectory`, `TrackingDirectoryWrapper`, `NRTCachingDirectory`, `FileSwitchDirectory`, `RateLimiter` |
| CAP-S6 | Locking through the operating system, through lock files, inside one process, or not at all | The four `LockFactory` implementations |

## Formats

Gate GE1. Baseline: per-format byte tests exist, and no index is interchangeable.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-F1 | Read and write every file of [05-formats.md](05-formats.md#files-of-the-default-codec) except the vector files, with Lucene's names and framing. CAP-V1 covers the vector files. | The `Lucene104` codec |
| CAP-F2 | Find a codec and a per-field format by the name a segment records, and choose a format per field when writing | `Codec.forName`, the per-field formats |
| CAP-F3 | Choose the stored-fields compression mode per index | `Lucene104Codec.Mode` |
| CAP-F4 | Write and read segment metadata: identifiers, versions, diagnostics, attributes, file list, index sort | `SegmentInfo`, `SegmentInfos`, `FieldInfos` |
| CAP-F5 | Check an index with the checks and the report sections of Lucene's checker | `CheckIndex` |

## Lazy reading

Gate GE2. Baseline: a reader decodes each segment into memory when it opens.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-R1 | Open a reader by reading metadata only. Memory grows with segments and fields, not with documents (R-S2). | `DirectoryReader.open` |
| CAP-R2 | Address each segment on its own, with its document base, live documents, and counts, and address the index as a whole | `LeafReader`, `LeafReaderContext` |
| CAP-R3 | Look up a term exactly, seek to the next term, iterate terms in order, intersect the terms with an automaton, and read term and field statistics | `Terms`, `TermsEnum` |
| CAP-R4 | Iterate the documents of a term in order, skip ahead, and read frequencies, positions, offsets, and payloads when asked. Read score bounds for skipping. | `PostingsEnum`, `ImpactsEnum` |
| CAP-R5 | Load the stored fields of one document, restricted to chosen fields | `StoredFields`, `StoredFieldVisitor` |
| CAP-R6 | Load the term vectors of one document | `TermVectors` |
| CAP-R7 | Read the doc values of a document for all five types, moving forward or jumping to a document; look up a term by ordinal | The five doc-values iterators |
| CAP-R8 | Read the norm of a document for a field | `NumericDocValues` for norms |
| CAP-R9 | Walk a point tree with a visitor, estimate how many points match, and read the minimum and maximum values | `PointValues` |
| CAP-R10 | Share a reader among threads, release its files at a defined moment, and notify caches when a segment closes | Reader reference counting and close listeners |
| CAP-R11 | Report the memory a reader holds | `Accountable` |

## Streaming search

Gate GE3. Baseline: a query returns every matching document with its score.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-Q1 | A query yields, per segment, an iterator over matching documents in order that can skip ahead. A match may be confirmed in a second, more expensive step. | `Weight`, `Scorer`, `DocIdSetIterator`, `TwoPhaseIterator` |
| CAP-Q2 | A score is computed only for documents that are collected. The engine knows an upper bound of the score for a range of documents and skips ranges that cannot compete. | `ImpactsEnum`, block-max and WAND scoring |
| CAP-Q3 | Collect the best documents by score or by sort, continue after a given document, count hits up to a threshold, and stop early | The top-docs collectors, `TotalHits` |
| CAP-Q4 | Sort by fields with missing values, multi-value selectors, and reverse order. Stop early when the index is sorted the same way. | `Sort`, `SortField`, the comparators |
| CAP-Q5 | Search segments in parallel on an executor the caller supplies | `IndexSearcher` with slices |
| CAP-Q6 | Rewrite queries, expand multi-term queries by the same methods, and enforce the clause limit | `Query.rewrite`, `MultiTermQuery` rewrites |
| CAP-Q7 | Explain a score, and report where a query matched inside a document | `Explanation`, `Matches` |
| CAP-Q8 | Supply collection and term statistics from outside, so that several indices score alike | `CollectionStatistics`, `TermStatistics` |
| CAP-Q9 | Cache the matches of frequent filters per segment under a policy, and limit the time a search may take | `LRUQueryCache`, `QueryTimeout` |
| CAP-Q10 | Compare queries for equality, hash them, and print them as Lucene prints them | `Query.equals`, `Query.toString` |

## Concurrent writing

Gate GE4. Baseline: the writer serves one thread and buffers one segment in memory.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-W1 | Add, update, and delete documents from many threads at once. Each thread fills its own buffer. Buffers flush by memory use or document count. | `IndexWriter`, the documents writer |
| CAP-W2 | Add a block of documents atomically, with a parent field | `addDocuments`, the parent field |
| CAP-W3 | Delete by term and by query, replace documents atomically, update doc values in place, and soft-delete | `deleteDocuments`, `updateDocument`, `updateDocValues`, soft deletes |
| CAP-W4 | Commit in two phases with user data, roll back, open in create or append mode, keep commits by policy, snapshot a commit, and keep files alive while they are in use | `prepareCommit`, `commit`, the deletion policies |
| CAP-W5 | Merge segments by policy on a scheduler the caller chooses: the concurrent scheduler with a bound on its threads, the serial scheduler, or a scheduler of the caller's own. A merge reads its sources lazily and writes as it goes, so its memory does not grow with the segment. | `TieredMergePolicy`, `ConcurrentMergeScheduler`, `forceMerge` |
| CAP-W6 | Open a reader from the writer that sees uncommitted changes. Reopen a reader and reuse its unchanged segments. | `DirectoryReader.open(IndexWriter)`, `openIfChanged` |
| CAP-W7 | Add whole indices, and sort an index at flush and merge time | `addIndexes`, index sorting |
| CAP-W8 | Report buffered memory, report a fatal error, and emit diagnostics to a sink | `ramBytesUsed`, `getTragicException`, `InfoStream` |
| CAP-W9 | Survive a crash at any point with the last completed commit intact (R-D1) | The commit protocol |

Upgrading an index of an earlier release is part of lane C (package C-01), because it
needs the formats of that release.

## Analytics access

Gate GE5.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-A1 | Map segment ordinals to index-wide ordinals, with memory accounting | `OrdinalMap` |
| CAP-A2 | Count and bound values through the point tree without visiting documents | `PointValues` estimates and extremes |
| CAP-A3 | Hand matching documents to a collector in bulk | `DocIdStream` |
| CAP-A4 | Use a skip index over doc values to jump over blocks that cannot match | `DocValuesSkipper` |
| CAP-A5 | Run distance, box, and polygon queries and distance sorts over geographic and Cartesian points as streaming queries | The `LatLon` and `XY` field queries |

## Vectors

Gate GE6. Lane package Q-14 delivers CAP-V5 after that gate, because it also needs the
block joins of the `join` module.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-V1 | Index float and byte vectors with Euclidean, dot-product, cosine, and maximum-inner-product similarity, up to a dimension limit the caller can raise to at least 16,000 | The vector fields, `VectorSimilarityFunction` |
| CAP-V2 | Build an HNSW graph with per-field parameters. For the same input, a deterministic build with the same scalar distance kernel on both sides gives the graph Java gives. | `Lucene99HnswVectorsFormat` |
| CAP-V3 | Find the top k vectors under a filter, with a candidate budget and the early-termination strategies | The vector queries, `KnnCollector` |
| CAP-V4 | Find all vectors above a similarity threshold | The vector similarity queries |
| CAP-V5 | Search vectors of nested documents and return one hit per parent | The diversifying children queries of `join` |
| CAP-V6 | Read and write the quantized formats, and rescore with the raw vectors | The scalar-quantized formats |
| CAP-V7 | Compute distances with vector instructions where the CPU has them, with a scalar fallback, directly on mapped file data | `VectorUtil`, the memory-segment scorers |

## Replication hooks

Gate GE7. These capabilities serve rucene-search's cluster release.

| ID | Capability | Lucene counterpart |
|---|---|---|
| CAP-P1 | Serialize the current segment set, and rebuild it in another process | `SegmentInfos.write`, `SegmentInfos.readCommit` |
| CAP-P2 | Open and refresh a reader from a supplied segment set, without a writer | `StandardDirectoryReader.open` |
| CAP-P3 | List the files of a segment set with lengths and checksums | `SegmentInfos.files`, `CodecUtil` |
| CAP-P4 | Keep a set of files alive while it is being copied | `incRefDeleter`, `decRefDeleter` |
| CAP-P5 | Open a writer on copied segments and continue with segment names no earlier writer used | Append mode and the segment counter |
| CAP-P6 | Persist a received segment set as a commit | `SegmentInfos.commit` |

## Extension interfaces

A user crate must be able to add its own components (R-E1, P20). rucene-search does so
for function scores, hybrid search, nested documents, and aggregations. The following
table states what each extension must be able to do. The shape of the interface is
ruscene's choice.

| Extension | An implementation can |
|---|---|
| Query | Yield matches per segment as an iterator that skips; confirm matches in a second step; score lazily; report score bounds; rewrite itself; explain a score; expose its terms; define equality and a text form |
| Collector | Receive matches per segment in order; ask for a score only when it needs one; tell the engine whether it needs scores at all, so that the engine can skip; stop early; be combined with other collectors; receive matches in bulk |
| Similarity | Compute a norm at index time; score from collection statistics, term statistics, frequency, and norm; explain the score |
| Sort and value source | Supply a value per document for sorting and scoring, with a missing value |
| Directory | Implement storage, or wrap another directory |
| Codec format | Add a postings, doc-values, or vector format under a name, and select it per field |
| Analysis component | Add a tokenizer, a token filter, or a character filter under a name |
| Merge policy and scheduler | Choose merges and decide when and where they run |
| Deletion policy | Decide which commits to keep |

Work package E3-07 freezes the search-side interfaces. An example crate outside the
workspace implements each one in CI. Each example has a twin in Java, so that the pair
forms an oracle ([07-conformance.md](07-conformance.md#oracle-recipes)).

## Cross-cutting requirements

| ID | Requirement | Source |
|---|---|---|
| X-1 | **Text model.** Terms are byte strings, compared as unsigned bytes. Offsets are UTF-16 code units wherever they reach the index or an oracle trace. | P06, P07 |
| X-2 | **Errors.** Corruption, a format that is too old or too new, a lock that cannot be obtained, use after close, end of input, and I/O failure are distinct errors. | P13 |
| X-3 | **No panic on data.** Index bytes, documents, and queries never cause a panic. | P13 |
| X-4 | **Memory accounting.** Every long-lived structure reports its size. No cache grows without a bound the caller sets. | rucene-search G7 |
| X-5 | **Threads.** The engine starts a thread only inside a background component of P14: the concurrent merge scheduler and the reopen thread. Each bounds its threads, and the caller can replace it. Search runs in parallel only on an executor the caller supplies. | P14 |
| X-6 | **Determinism.** With an injected seed and a serial scheduler, two runs produce the same files. | P14, P05 |
| X-7 | **Limits.** The limits of [05-formats.md](05-formats.md#limits) hold, with the same errors at the boundary. | P08 |

## rucene-search levels

rucene-search gates its milestones on six contract levels (I03). The following table
states what each level needs and when it passes.

| Level | Name | Needs | Passes at |
|---|---|---|---|
| L0 | Storage | CAP-S1 to CAP-S6, and the fault-injecting directory of the test-support crate | GE1 |
| L1 | Write path | CAP-F1 to CAP-F5, CAP-W1 to CAP-W9, and from lazy reading CAP-R1 to CAP-R5 and CAP-R7 | GE4 |
| L2 | Search and analysis | CAP-Q1 to CAP-Q10, the extension interfaces, and the modules `analysis-common`, `queries`, `queryparser`, `highlighter`, `join`, `grouping`, `suggest`, and `memory` | GE3, and the lane packages A-01 to A-05, Q-01 to Q-06, and Q-08 |
| L3 | Analytics | CAP-A1 to CAP-A5, the diversified collector of `misc`, and two prefix-tree types of `spatial-extras` | GE5, Q-08, and G-03 |
| L4 | Vectors | CAP-V1 to CAP-V7 | GE6 and Q-14 |
| L5 | Cluster | CAP-P1 to CAP-P6 | GE7 |

A level passes when rucene-search's contract suite for that level passes (R-K1). The
column "Passes at" names the gate and the lane packages after which that is expected.
Inside a lane package, a level needs only the ledger rows that carry that level or an
earlier one in the column `rucene_search_level`. It does not need the whole package.

Two consequences follow from the order of D05:

- **L1 passes after L2's engine part.** Lazy reading and streaming search come before the
  concurrent writer. rucene-search's first engine milestone needs L1, so it starts at
  GE4. The plan runs E3 and E4 side by side after GE2 to shorten the wait.
- **L2 needs breadth lanes.** rucene-search's contract requires whole modules. The lane
  packages named above therefore have priority inside their lanes.

rucene-search's contract also states fourteen general requirements. The following table
maps them.

| rucene-search requirement | Covered here by |
|---|---|
| G1 toolchain | R-T1 |
| G2 equivalence | R-B2 |
| G3 concurrency | R-C1 |
| G4 execution model | R-C3, X-5 |
| G5 storage abstraction | CAP-S1, CAP-S5 |
| G6 errors | X-2, X-3 |
| G7 memory accounting | X-4, CAP-R11, CAP-W8 |
| G8 footprint | R-S2 |
| G9 durability | R-D1 |
| G10 determinism | X-6 |
| G11 format stability | Release criterion 5 of [01-product-spec.md](01-product-spec.md#release-criteria) |
| G12 speed | R-P1, R-P2 |
| G13 extension points | The extension interfaces, and the packages Q-02 and Q-05 for the parser hook and the collapsing collector |
| G14 whole modules | I02 |

## What stays

D02 keeps the public API. The following parts of today's API are expected to stay:

- The module paths: `ruscene::store`, `codecs`, `index`, `search`, `analysis`, `document`,
  `geo`, `util`, `suggest`, and `facet`.
- The query types and their constructors.
- The document and field model.
- `IndexWriter`, `IndexReader`, and `IndexSearcher` as the entry points.

The following parts change:

- Methods that return whole collections, such as every posting of a term or every match
  of a query, gain streaming counterparts. The collecting forms stay as conveniences, so
  nothing is removed.
- The writer takes shared access instead of exclusive access. O02 asks the owner to
  confirm this change.
- Terms become bytes, and offsets become UTF-16 code units. O02 asks the owner to confirm
  these two changes as well.
