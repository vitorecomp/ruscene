# Benchmarks

Status: draft 1, 2026-12-02. **No measurement against Java Lucene exists yet.** This
document defines the method. Results appear here when work package E0-06 records the
first Java baselines.

## Scope

This document defines how ruscene is measured against Java Lucene 10.6.0: the environment,
the corpora, the tasks, the metrics, the pass rules, and the report format. It implements
D07 and the requirements R-S1, R-S2, and R-P1 to R-P3 of
[specs/01-product-spec.md](../specs/01-product-spec.md#requirements).

The tasks are the engine benchmarks that rucene-search's engine contract names (its
requirement G12), so that a result here can be related to a server result there.

Several values in this document are proposed defaults that nobody confirmed. Each one is
marked as proposed. Open point O08 covers the machine, the corpora, and the JVM settings.

## What is compared

Two libraries run the same task on the same data under the same limits:

| System | Version | Configuration |
|---|---|---|
| Reference | Java Lucene 10.6.0, the released jars, on the JDK of the reference kit | Default codec. Maximum heap of 4 GB, which is half of the memory limit, as in rucene-search's method. Initial heap and garbage collector left to the JVM. The options `--add-modules jdk.incubator.vector` and `--enable-native-access=ALL-UNNAMED`, which Lucene asks for, so that it uses vector instructions and read advice. |
| ruscene | The revision under test, release profile | Default features. No setting that the reference does not also have. |

Both sides use the same settings wherever a setting exists on both: the indexing buffer of
16 MB that Lucene defaults to, the default merge policy, the standard analyzer, and the
number of threads the task states. A setting changed on one side is changed on the other.

Neither side is tuned for a task.

## Environment

The following environment is proposed (O08). It is the environment of rucene-search's
bench lab.

| Item | Value |
|---|---|
| Host | A workstation with 128 cores and 236 GB of RAM, Linux on x86_64 |
| Container runtime | podman |
| Limits for the system under test | 4 CPUs and 8 GB of memory, no swap |
| Storage | A local volume, the same device for both systems |
| Driver | One benchmark program per side. Each reads the same corpus file and the same query file. |

The same method is repeated on an aarch64 host before version 1.0 ships (release
criterion 3 of [specs/01-product-spec.md](../specs/01-product-spec.md#release-criteria)).

## Corpora

The following corpora are proposed (O08). The first four are the ones rucene-search's
bench lab downloads, and its `docs/benchmarks.md` states their declared sizes.

| Corpus | Shape | Used by |
|---|---|---|
| `geonames` | Many short documents | Text queries, sorting, indexing |
| `pmc` | Long text documents | Phrase queries, indexing of long text, the scale index |
| `nyc_taxis` | Numeric and geographic fields | Ranges, doc values, points, geographic queries |
| One million vectors of 128 dimensions | Dense vectors | The vector tasks |
| `europarl.lines.txt.gz` from Lucene's test framework | A small line file | Smoke runs in CI. It does not gate. |

Both sides read a corpus from the same line file, in the same order.

## Tasks

Each engine gate from GE3 on has its tasks, and a gate judges only its own. Later gates
rerun the earlier tasks, and version 1.0 requires all of them to pass (release criterion 3
of [specs/01-product-spec.md](../specs/01-product-spec.md#release-criteria)). The last
column names the requirement that judges the speed of the task. R-P3 judges the memory of
every task.

| Gate | Task | What runs | Speed rule |
|---|---|---|---|
| GE3 | `term` | Term queries of high, medium, and low frequency, top 10 | R-P2 |
| GE3 | `and-2`, `and-3`, `or-2`, `or-3` | Boolean conjunctions and disjunctions of two and three terms, top 10 | R-P2 |
| GE3 | `phrase` | Exact phrase queries of two and three terms, top 10 | R-P2 |
| GE3 | `prefix`, `wildcard`, `fuzzy` | Multi-term queries, top 10 | R-P2 |
| GE3 | `range` | Numeric range queries through points, top 10 | R-P2 |
| GE3 | `sort-numeric` | A term query sorted by a numeric doc-values field, top 10 | R-P2 |
| GE3 | `analyze-standard` | The standard analyzer over the long-text corpus | R-P1, in tokens per second |
| GE4 | `index-bulk` | Indexing a corpus with four threads, then a commit | R-P1 |
| GE4 | `index-update` | Indexing in which half of the operations replace a document by identifier | R-P1 |
| GE4 | `lookup-id` | Looking up documents by identifier while indexing continues | R-P2, in lookups per second |
| GE4 | `reopen` | Reopening a near-real-time reader after a batch of updates | R-P1, as a duration |
| GE4 | `force-merge` | Merging the indexed corpus down to one segment | R-P1, as a duration |
| GE5 | `dv-sum` | Summing a numeric doc-values field over the matches of a query | R-P2 |
| GE5 | `ord-count` | Counting matches by the ordinals of a keyword field | R-P2 |
| GE5 | `point-count` | Counting the documents in a numeric range through the point tree | R-P2 |
| GE5 | `geo-distance` | A geographic distance query, top 10 | R-P2 |
| GE6 | `hnsw-build` | Indexing the vector corpus with Lucene's default graph parameters | R-P1 |
| GE6 | `knn-10`, `knn-100` | Nearest-neighbour queries at k of 10 and of 100 | R-P2 |
| GE6 | `knn-filtered` | A nearest-neighbour query under a filter that keeps 10% of the documents | R-P2 |
| GE7 | `segment-copy` | Copying a segment set to another directory, installing it, and reopening the reader | R-P1, as a duration |
| GQ | `highlight-unified` | Unified highlighting of the top 10 hits of term queries on the long-text corpus | R-P2 |
| GQ | `expression-sort` | A term query sorted by an expression over two numeric fields, top 10 | R-P2 |

The two tasks of gate GQ belong to the packages Q-03 and Q-12. They are measured when
those packages close.

Three rules apply to every task:

- **Same work.** Both sides report the hit count of every query. A task whose counts
  differ between the sides is invalid, because the sides did different work.
- **Warm-up.** A query task runs its query set once without measuring, then measures.
  Both sides run the same number of warm-up operations.
- **Threads.** A query task runs once with one client thread and once with four. Both
  runs are judged.

## Measurements

| Metric | Definition | Requirement |
|---|---|---|
| Throughput of an indexing task | Documents per second from the first document to the end of the commit. For `analyze-standard`: tokens per second. | R-P1 |
| Throughput of a query task | Queries per second over the measured phase. For `lookup-id`: lookups per second. | R-P2 |
| Duration | For `reopen`, `force-merge`, and `segment-copy`: the median time of the operation | R-P1 |
| Memory under load | Anonymous resident memory of the process (`RssAnon` in `/proc/<pid>/status`), sampled every 100 ms. The peak over the task is judged. The mean is reported. | R-P3 |
| Recall | Recall at k of the vector queries against exact nearest neighbours | Gate GE6 |
| Index size | Bytes on disk after the task | Informational |

**Why anonymous memory.** Both sides read index files through the page cache. Those pages
belong to the kernel, are reclaimable, and are alike on both sides. Anonymous memory is
what each side itself allocates: for the reference, the JVM heap and its native
allocations; for ruscene, its heap.

**What the memory ratio depends on.** The JVM uses as much of its heap as it is given
before it collects, so the reference's figure depends on the maximum heap. The gate uses
the 4 GB heap stated above. A second run of the reference is reported for information:
with the smallest maximum heap at which its throughput stays within 5% of the first run.
That second ratio shows how much of the difference the heap setting explains.

## Procedure

1. Start a fresh container with the limits.
2. Build the index for the task, or reuse the one the gate's indexing task built with the
   same side.
3. Read the index once, so that both sides start with a warm page cache.
4. Run the warm-up, then the measured phase. Sample memory throughout.
5. Record the hit counts, and compare them with the other side's.
6. Repeat until three runs exist per side.
7. Take the median of each metric over the runs. If the runs of a metric vary by more
   than 5%, add runs before judging.

## Pass rules

A task passes when every row of the following table that applies to it holds on the
medians (P15).

| Metric | Rule |
|---|---|
| Throughput | ruscene is at least 95% of the reference (R-P1, R-P2) |
| Duration | ruscene is at most 105% of the reference (R-P1) |
| Memory under load, peak | ruscene is at most 50% of the reference (R-P3) |
| Recall | The absolute difference is at most 0.01 at equal parameters (gate GE6) |

Results better than parity are recorded as stretch results. They do not change the rule
(D07).

## Scale gate

The scale gate shows that ruscene works on an index larger than memory (R-S1). The sizes
are proposed: an index of 20 GB in a container limited to 2 GB.

Java Lucene builds the index once from the long-text corpus, so that the two read steps
do not depend on ruscene's writer. The merge and commit steps run ruscene's writer on a
copy. The following table lists the steps:

| Step | Gate | Passes when |
|---|---|---|
| Open a reader | GE2 | It completes, and the reader's heap stays within the footprint rules below |
| Run the query tasks of GE3 | GE2 | They complete with the hit counts of the reference and without exceeding the limit. Speed is not judged on this index. |
| Force a merge with ruscene's writer | GE4 | It completes without exceeding the limit |
| Commit and reopen | GE4 | They complete |

## Footprint

R-S2 has two parts. Both are measured as live heap bytes with a counting allocator in a
dedicated test program, not as resident memory.

| Rule | Measurement |
|---|---|
| An idle empty index with one writer and one reader holds at most 256 KB. | The heap bytes live after opening both, minus the bytes live before |
| Reader memory follows segments and fields, not documents. | Two indices with the same fields, the same number of segments, and no deleted documents, one with ten times the documents of the other. The larger reader may hold at most 10% more heap. The 10% is proposed. |

A reader of an index with deleted documents may hold one bit per document for the live
documents, as Lucene's reader does.

## Micro-benchmarks

Lucene ships 38 micro-benchmarks in its `benchmark-jmh` module, for example postings
advance, group-varint decoding, doc-values bulk decoding, and vector distance. Work
package T-05 provides a ruscene benchmark for each.

Micro-benchmarks do not gate. They explain a task result, and they guard a kernel against
regression between gates.

## Existing numbers

The README at revision `19d6366` reported one run of the repository's own harness,
`cargo bench`, with 50,000 documents and 2,000 queries per query type:

| Operation | Reported throughput |
|---|---:|
| Adding documents | 142,045 per second |
| Term queries | 1,133 per second |
| Phrase queries | 462 per second |
| Boolean queries | 466 per second |

These figures are kept for the record. They are not results in the sense of this
document: no Java Lucene number was measured beside them, and the machine and its limits
were not stated. This specification did not rerun them.

## Results

No measurement exists yet. The following tables are filled by the bench lab.

### Speed and memory

| Gate | Tasks | Reference | ruscene | Ratio | Pass |
|---|---|---:|---:|---:|:-:|
| GE3 | Query tasks | not measured | not measured | - | - |
| GE4 | Indexing tasks | not measured | not measured | - | - |
| GE5 | Analytics tasks | not measured | not measured | - | - |
| GE6 | Vector tasks | not measured | not measured | - | - |
| GE7 | `segment-copy` | not measured | not measured | - | - |
| GQ | `highlight-unified`, `expression-sort` | not measured | not measured | - | - |

### Scale and footprint

| Check | Limit | ruscene | Pass |
|---|---:|---:|:-:|
| Idle empty index | 256 KB | not measured | - |
| Reader heap at ten times the documents | 110% | not measured | - |
| 20 GB index: open and query | 2 GB | not measured | - |
| 20 GB index: force merge | 2 GB | not measured | - |

## Report format

Each run writes one JSON document with the following fields, so that results can be
compared across revisions:

| Field | Content |
|---|---|
| `run` | Identifier, date, kernel, architecture, limits |
| `systems` | For ruscene: revision and features. For the reference: Lucene version, JDK version, and JVM options. |
| `corpus` | Name, checksum of the line file, number of documents |
| `tasks` | Per task: throughput or latency of every run and the median, peak and mean anonymous memory, recall where it applies, and the result of the hit-count comparison |
| `index` | Size on disk and number of segments |
| `excluded` | Tasks excluded, each with its reason |

## Limits of the method

- One host runs both sides in turn. Results on other hardware can differ.
- The limits model one machine size. A result at 4 CPUs and 8 GB does not prove parity at
  2 CPUs or at 32 GB.
- The tasks start with a warm page cache. Only the scale gate shows behaviour when the
  index does not fit in memory.
- The memory ratio depends on the JVM heap setting. The informational second run shows by
  how much.
- A benchmark shows speed on its corpus and tasks. The oracles, the interchange suite,
  and the differential suite, not the benchmarks, show that results are correct.
