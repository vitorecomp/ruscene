# Plan for the breadth lanes

Status: draft 1, 2026-12-02.

This plan covers every Lucene module except `core`: analysis, the query modules, spatial,
the other codecs, and the tools. It also covers two parts of `core` that belong with their
lanes: the analysis base (A-01) and the geometry (G-01). It follows the format, the
definition of done, and the rules of
[08-plan-engine.md](08-plan-engine.md#how-to-read-this-plan). It carries no dates (I04).

## Summary

Five lanes run beside the engine lane (D05):

| Lane | Content | Gate | Packages |
|---|---|---|---:|
| A | Analysis: the analysis base, `analysis-common`, and the eight language and library modules | GA | 12 |
| Q | Query modules: `queries`, `queryparser`, `highlighter`, `join`, `grouping`, `suggest`, `facet`, `memory`, `misc`, `sandbox`, `monitor`, `classification`, `expressions`, `replicator` | GQ | 14 |
| G | Spatial: the geometry of `core`, `spatial3d`, `spatial-extras` | GG | 4 |
| C | Codecs: `backward-codecs` and `codecs` | GC | 2 |
| T | Tools: test support, examples, the index inspector, the benchmark runner, micro-benchmarks | GT | 5 |

A lane does not wait for the whole engine. Each package states what it needs. Three
entry conditions recur:

- **GE0**: the package needs only the workspace, the harnesses, and the conventions.
- **E3-07**: the package defines queries, scorers, or collectors, so it waits for the
  frozen extension interfaces. Building it on the eager engine would mean building it
  twice.
- **An engine gate**: the package needs lazy readers (GE2), the writer (GE4), vectors
  (GE6), or replication (GE7).

Code that exists today keeps working while it waits. Package E2-05 and milestone E3 move
it to the new internals.

## Priority inside the lanes

rucene-search's contract level L2 requires whole modules (I03). The packages that hold
them come first in their lanes:

- Lane A: A-01 to A-05.
- Lane Q: Q-01 to Q-06, and Q-08.
- Lane G: G-03, which holds the two prefix-tree types that level L3 names.

Inside these packages, the ledger rows that carry a level in the column
`rucene_search_level` come first.

The packages that rebuild most of a wrapped library come last: A-11, A-12, and G-04 (K5).

## Lane A: Analysis

- **Goal**: every analysis component of Lucene exists under its registered name and yields
  the same tokens (R-B3).
- **Gate**: GA.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| A-01 | Analysis base: the token model with every attribute, analyzer reuse, offset correction of character filters, token graphs, the standard tokenizer, and the registry of analysis names | `core`: `analysis` | GE0 | The token recipe for the standard analyzer on the corpora. A component is found by name. |
| A-02 | `analysis-common`, generic components: the core tokenizers and filters, miscellaneous filters, n-grams, shingles, patterns, paths, character filters, synonyms, compounds, common grams, payloads, collation, custom analyzers built from names | `ruscene-analysis-common` | A-01 | Analysis conformance for every component and name of the package |
| A-03 | `analysis-common`, languages: analyzers, stemmers, normalizers, and stop-word lists for each language package | `ruscene-analysis-common` | A-01 | Same |
| A-04 | Hunspell: dictionaries, affix rules, stemming, and suggestions | `ruscene-analysis-common` | A-01 | Stems and suggestions equal Java's on Lucene's test dictionaries. |
| A-05 | Snowball: the audit of the existing translation and the rest of the Snowball package | `ruscene-analysis-common` | A-01 | The existing Snowball oracle, in the harness, for every stemmer |
| A-06 | `analysis-phonetic`: the audit of the existing encoders and filters | `ruscene-analysis-phonetic` | A-01 | The existing phonetic oracles, in the harness |
| A-07 | `analysis-kuromoji`: Japanese tokenizer, filters, dictionary reader, user dictionaries | `ruscene-analysis-kuromoji` | A-02 | Analysis conformance on Japanese text, in every tokenizer mode |
| A-08 | `analysis-nori`: Korean tokenizer, filters, dictionary reader, user dictionaries | `ruscene-analysis-nori` | A-02 | Analysis conformance on Korean text |
| A-09 | `analysis-smartcn`: Chinese sentence and word segmentation with its dictionaries | `ruscene-analysis-smartcn` | A-01 | Analysis conformance on Chinese text |
| A-10 | `analysis-stempel` and `analysis-morfologik`: Polish stemming, and dictionary lemmatization for Polish and Ukrainian | `ruscene-analysis-stempel`, `ruscene-analysis-morfologik` | A-01 | Analysis conformance on Polish and Ukrainian text |
| A-11 | `analysis-icu`: normalization, folding, transliteration, collation keys, rule-based tokenization | `ruscene-analysis-icu` | A-01, O03 | Analysis conformance against ICU4J 77.1 through Lucene |
| A-12 | `analysis-opennlp`: a model runtime, and the tokenizer and filters built on it | `ruscene-analysis-opennlp` | A-01, O04 | Analysis conformance with the models of Lucene's tests |

## Lane Q: Query modules

- **Goal**: every feature of the query modules exists and gives Java's results.
- **Gate**: GQ.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| Q-01 | `queries`: function queries and value sources, more-like-this, common terms, intervals, spans, payload queries. The vector value sources are in Q-14. | `ruscene-queries` | E3-07 | The `query`, `function`, and `interval` recipes |
| Q-02 | `queryparser`: the classic, multi-field, simple, complex-phrase, extensible, flexible, surround, and XML parsers | `ruscene-queryparser` | GE0 for the parsers that build core queries. A parser that builds queries of `queries` or `sandbox` needs Q-01 or Q-09. The query types that the module defines need E3-07. | The `query-parser` recipe for every parser, with the cases of Lucene's parser tests |
| Q-03 | `highlighter`: the plain, unified, fast-vector, and match highlighters, with Java's sentence and word boundaries | `ruscene-highlighter` | E3-07, A-01, Q-01, Q-08 | Fragments equal Java's on the corpora. The task `highlight-unified`. |
| Q-04 | `join`: block joins and query-time joins. Vector search over nested documents is in Q-14. | `ruscene-join` | E3-07 | The `query` recipe on nested and joined data |
| Q-05 | `grouping`: two-pass grouping, block grouping, distinct values, and collapsing | `ruscene-grouping` | E3-07, Q-01 | Groups and group heads equal Java's. |
| Q-06 | `suggest`: spell checkers, suggesters, and completion fields with their postings formats | `ruscene-suggest` | GE0 for what works on a term list or builds an FST. What searches or writes an index needs E3-07, and GE4 if it writes. Completion fields also need GE1. | The existing suggester and spelling oracles, in the harness. Completion results equal Java's. |
| Q-07 | `facet`: the taxonomy index, sorted-set facets, range facets, associations, facet sets, drill-down, and drill-sideways | `ruscene-facet` | E3-07, GE4 | Counts and drill results equal Java's. A taxonomy index is interchangeable. |
| Q-08 | `memory` and `misc`: the in-memory index of one document; index utilities, extra collectors, and extra directories | `ruscene-memory`, `ruscene-misc` | GE2, E3-07 | The in-memory index answers queries as a stored index does. |
| Q-09 | `sandbox`: experimental queries, fields, facets, and codecs | `ruscene-sandbox` | E3-07, Q-01. The facet types need Q-07, and the vector formats need GE6. | The recipes of each family |
| Q-10 | `monitor`: stored queries matched against documents, with presearchers | `ruscene-monitor` | Q-08, A-02 | Matches equal Java's. |
| Q-11 | `classification`: the document classifiers | `ruscene-classification` | Q-01, Q-05 | Assigned classes and scores equal Java's. |
| Q-12 | `expressions`: the parser, the interpreter, bindings, and the value sources and sort fields built from expressions | `ruscene-expressions` | E3-07 | Values equal Java's for the cases of Lucene's expression tests. The task `expression-sort`. |
| Q-13 | `replicator`: index replication primitives | `ruscene-replicator` | GE7 | A replica converges on its source. |
| Q-14 | Vector parts of the query modules: nearest-neighbour search over nested documents in `join` (CAP-V5), and the vector value sources of `queries` | `ruscene-join`, `ruscene-queries` | GE6, Q-01, Q-04 | Results equal Java's on nested documents with vectors, with one hit per parent. |

## Lane G: Spatial

- **Goal**: every geometry and spatial feature exists and gives Java's results.
- **Gate**: GG.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| G-01 | Geometry of `core`: the audit of the existing shapes, encodings, tessellator, and relations | `core`: `geo` | GE0 | The existing geometry oracles, in the harness |
| G-02 | `spatial3d`: shapes, relations, and bounds on the sphere and the ellipsoid, and the point field built on them | `ruscene-spatial3d` | G-01. The point field and its query need E3-07. | The `spatial3d` recipe on seeded shapes |
| G-03 | `spatial-extras`, prefix trees: the geohash, quad, packed-quad, and number-range trees, with the parts of Spatial4j they use | `ruscene-spatial-extras` | G-01, O05 | Cells and their relations equal Java's on seeded shapes. |
| G-04 | `spatial-extras`, the rest: the spatial strategies and their queries, the S2 tree, serialized geometries, and the bridge to `spatial3d`, with the parts of Spatial4j and S2 they use | `ruscene-spatial-extras` | G-02, G-03, E3-07 | The `spatial` recipe |

## Lane C: Codecs

- **Goal**: ruscene reads what older Lucene releases wrote, and offers Lucene's
  alternative formats.
- **Gate**: GC.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| C-01 | `backward-codecs`: the formats of earlier releases, read side, and the upgrade of an old index to the current format | `ruscene-backward-codecs` | GE2. The vector formats need GE6, and the upgrade needs GE4. | Part 4 of the interchange suite on Lucene's 415 old-format indices (R-I5). Java's `CheckIndex` passes on an upgraded index. |
| C-02 | `codecs`: the SimpleText codec and the alternative postings and vector formats | `ruscene-codecs` | GE2. The vector format needs GE6. | Parts 1 and 2 of the interchange suite with each format selected |

## Lane T: Tools

- **Goal**: the functions of [02-scope.md](02-scope.md#tool-functions).
- **Gate**: GT.

| ID | Package | Owns | Needs | Proves |
|---|---|---|---|---|
| T-01 | Test support, the rest: the randomized writer, the asserting and the failing codec, the format conformance suites, the search and analysis checkers, geometry generators | `ruscene-test-framework` | E0-08. Each part follows the engine milestone it tests. | Each suite passes on ruscene's own implementations and fails on a deliberately broken one. |
| T-02 | Examples: one per program of `demo` | `ruscene-demo` | GE4, A-02, Q-01, Q-02. The facet examples need Q-07, Q-09, and Q-12, and the vector example needs GE6. | Each example runs in CI and prints what the Java program prints. |
| T-03 | Index inspector: the command-line tool with Luke's model functions | `ruscene-luke` | GE4, GA, Q-01, Q-02, Q-08, O10 | A scripted session per function, on a Java-written index |
| T-04 | Benchmark runner: algorithm files, tasks, content feeds, and the quality package | `ruscene-benchmark` | GE4. A task waits for the package that owns what it runs: A-02, Q-01, Q-02, Q-03, Q-07, or G-04. | The algorithm files of Lucene's `benchmark/conf` run to completion. |
| T-05 | Micro-benchmarks: one per upstream class | `ruscene-benchmark-micro` | The package that owns each kernel | Each benchmark runs. Results feed [docs/benchmarks.md](../docs/benchmarks.md). |

## What the packages cover

The following table counts, per package, the Lucene types the ledger tool assigns to it,
their size, the ledger rows among them, and how many rows have a namesake.
The tool packages have no rows, because [02-scope.md](02-scope.md#tool-functions) scopes
them by function.

<!-- generated:revision:begin -->
The generated tables and the data files describe ruscene at revision `19d6366` and
Lucene 10.6.0.
<!-- generated:revision:end -->

<!-- generated:packages-breadth:begin -->
| Package | Lucene types | Lucene lines | Features | With a namesake |
|---|---:|---:|---:|---:|
| A-01 | 54 | 8,308 | 28 | 7 (25%) |
| A-02 | 222 | 73,453 | 182 | 124 (68%) |
| A-03 | 215 | 30,263 | 161 | 78 (48%) |
| A-04 | 35 | 7,837 | 5 | 1 (20%) |
| A-05 | 35 | 26,454 | 33 | 30 (91%) |
| A-06 | 8 | 853 | 8 | 8 (100%) |
| A-07 | 54 | 7,840 | 29 | 0 (0%) |
| A-08 | 36 | 4,339 | 14 | 0 (0%) |
| A-09 | 18 | 2,572 | 4 | 0 (0%) |
| A-10 | 23 | 3,690 | 8 | 0 (0%) |
| A-11 | 22 | 2,501 | 12 | 0 (0%) |
| A-12 | 17 | 1,569 | 8 | 0 (0%) |
| C-01 | 160 | 59,951 | 79 | 0 (0%) |
| C-02 | 86 | 27,890 | 25 | 0 (0%) |
| G-01 | 27 | 7,952 | 19 | 19 (100%) |
| G-02 | 103 | 28,869 | 54 | 0 (0%) |
| G-03 | 15 | 3,622 | 11 | 0 (0%) |
| G-04 | 50 | 8,562 | 48 | 0 (0%) |
| Q-01 | 147 | 22,053 | 125 | 36 (29%) |
| Q-02 | 221 | 29,402 | 26 | 2 (8%) |
| Q-03 | 90 | 14,572 | 85 | 10 (12%) |
| Q-04 | 25 | 6,234 | 12 | 3 (25%) |
| Q-05 | 32 | 5,880 | 32 | 4 (12%) |
| Q-06 | 74 | 14,147 | 78 | 38 (49%) |
| Q-07 | 92 | 18,031 | 77 | 6 (8%) |
| Q-08 | 31 | 8,567 | 30 | 1 (3%) |
| Q-09 | 113 | 23,098 | 70 | 1 (1%) |
| Q-10 | 39 | 5,287 | 28 | 1 (4%) |
| Q-11 | 15 | 3,099 | 15 | 0 (0%) |
| Q-12 | 17 | 4,035 | 6 | 0 (0%) |
| Q-13 | 11 | 2,396 | 7 | 1 (14%) |
| Q-14 | 13 | 1,723 | 12 | 1 (8%) |
| T-01 | 212 | 83,820 | 0 | - |
| T-02 | 16 | 3,900 | 0 | - |
| T-03 | 136 | 21,737 | 0 | - |
| T-04 | 116 | 14,630 | 0 | - |
| T-05 | 40 | 8,303 | 0 | - |
<!-- generated:packages-breadth:end -->

## What can delay this plan

| Cause | Effect | Response |
|---|---|---|
| E3-07 slips | Most of lane Q and G-04 wait | Lanes A and C, G-03, and parts of Q-02 and Q-06 do not depend on it. |
| O03, O04, or O05 stays open | A-11, A-12, or G-03 cannot start | A-11 and A-12 are the last packages of their lane. G-03 serves level L3 of rucene-search, so O05 is the most urgent of the three. |
| A dictionary or a model cannot be redistributed (O11) | The module ships without its data | The crate loads the data from a path the user supplies. |
| Java behaviour that no Rust library reproduces: break iterators, collators, the regular-expression dialect | Q-03 and parts of A-02 stall | [02-scope.md](02-scope.md#jdk-behaviour) lists each case. The package ports the behaviour and proves it with an oracle. |
