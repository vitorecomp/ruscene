# Scope

Status: draft 1, 2026-12-02.

This document states which parts of the Lucene repository ruscene ports, and in which
form. [04-feature-ledger.md](04-feature-ledger.md) then lists the features inside that
scope.

## Scope rule

ruscene ports every source module of Lucene 10.6.0 (I02). A module takes one of three
forms:

- **Port**: every feature of the module exists in ruscene and behaves like the reference.
- **Adapted**: the module is a tool, a desktop program, a wrapper around a Java library,
  or an analyzer that depends on dictionary data. ruscene delivers its function in the
  form that the section [Adapted modules](#adapted-modules) states.
- **Not ported**: the module has no function outside the Java build.

The port is behaviour-complete (D01). "Every feature" never means "every class".

## Modules

The following table lists the 35 source modules of the reference, the crate that holds
each one in the workspace (D04), its plan lane (D05), and its form.

<!-- generated:scope-modules:begin -->
| Lucene module | Crate | Lane | Form | Content |
|---|---|:-:|---|---|
| `core` | `ruscene-core` | E | port | Index writer and readers, codecs, storage, search, analysis base, documents, geometry, and utilities |
| `analysis-common` | `ruscene-analysis-common` | A | port | Analyzers, tokenizers, and filters in 40 language packages, plus generic components |
| `analysis-icu` | `ruscene-analysis-icu` | A | adapted | ICU normalization, folding, transliteration, collation, and rule-based tokenization |
| `analysis-kuromoji` | `ruscene-analysis-kuromoji` | A | adapted | Japanese morphological analysis with its dictionary |
| `analysis-morfologik` | `ruscene-analysis-morfologik` | A | adapted | Dictionary-based lemmatization for Polish and Ukrainian |
| `analysis-nori` | `ruscene-analysis-nori` | A | adapted | Korean morphological analysis with its dictionary |
| `analysis-opennlp` | `ruscene-analysis-opennlp` | A | adapted | Sentence detection, tokenization, tagging, chunking, lemmatization, and name finding from OpenNLP models |
| `analysis-phonetic` | `ruscene-analysis-phonetic` | A | adapted | Phonetic encoders and filters |
| `analysis-smartcn` | `ruscene-analysis-smartcn` | A | adapted | Simplified Chinese segmentation with its dictionary |
| `analysis-stempel` | `ruscene-analysis-stempel` | A | adapted | Polish stemming with its stemmer table |
| `backward-codecs` | `ruscene-backward-codecs` | C | port | Codecs of earlier Lucene releases, to read older indices |
| `benchmark` | `ruscene-benchmark` | T | adapted | Benchmark runner driven by algorithm files, and quality (TREC) evaluation |
| `benchmark-jmh` | `ruscene-benchmark-micro` | T | adapted | Micro-benchmarks of hot kernels |
| `classification` | `ruscene-classification` | Q | port | Document classifiers |
| `codecs` | `ruscene-codecs` | C | port | Alternative codecs: SimpleText, block-tree with ordinals, bloom, direct, FST, uniform-split, and a bit-vector format |
| `core.tests` | - | - | not ported | A test of the Java module system |
| `demo` | `ruscene-demo` | T | adapted | Example programs |
| `expressions` | `ruscene-expressions` | Q | adapted | Arithmetic expression language over document values |
| `facet` | `ruscene-facet` | Q | port | Taxonomy, sorted-set, range, and association faceting, drill-down, and drill-sideways |
| `grouping` | `ruscene-grouping` | Q | port | Result grouping and collapsing |
| `highlighter` | `ruscene-highlighter` | Q | port | Plain, unified, fast-vector, and match highlighters |
| `join` | `ruscene-join` | Q | port | Block joins, query-time joins, and nested vector search |
| `luke` | `ruscene-luke` | T | adapted | Index inspection tool |
| `memory` | `ruscene-memory` | Q | port | In-memory index of a single document |
| `misc` | `ruscene-misc` | Q | port | Index utilities, extra collectors, and extra directories |
| `monitor` | `ruscene-monitor` | Q | port | Stored queries matched against a stream of documents |
| `queries` | `ruscene-queries` | Q | port | Function queries, more-like-this, intervals, spans, and payload queries |
| `queryparser` | `ruscene-queryparser` | Q | port | Classic, simple, complex-phrase, flexible, surround, and XML query parsers |
| `replicator` | `ruscene-replicator` | Q | port | Index replication primitives |
| `sandbox` | `ruscene-sandbox` | Q | port | Experimental queries, fields, and codecs |
| `spatial-extras` | `ruscene-spatial-extras` | G | adapted | Spatial strategies on prefix trees and serialized geometries |
| `spatial-test-fixtures` | `ruscene-test-framework` | T | adapted | Random geometry generators for tests |
| `spatial3d` | `ruscene-spatial3d` | G | port | Geometry on the sphere and the ellipsoid |
| `suggest` | `ruscene-suggest` | Q | port | Spell checkers and suggesters |
| `test-framework` | `ruscene-test-framework` | T | adapted | Test support: mock directories, randomized writers, checkers, and asserting codecs |
<!-- generated:scope-modules:end -->

The lanes are: **E** engine, **A** analysis, **Q** query modules, **G** spatial, **C**
codecs, and **T** tools. [08-plan-engine.md](08-plan-engine.md) covers lane E, and
[09-plan-breadth.md](09-plan-breadth.md) covers the others.

The table gives one lane per module. Two parts of `core` are planned in other lanes: its
analysis base in lane A (package A-01), and its geometry in lane G (package G-01).

Two crates have no Lucene module behind them:

- `ruscene` is the facade that keeps today's module paths (P01).
- `ruscene-oracle` holds the shared oracle harness (P19).

## Sizes

The following table gives the size of each module in the reference. Lines are counted as
`wc -l` counts them. Test methods are counted by their signature and are approximate.

<!-- generated:lucene-sizes:begin -->
| Lucene module | Source files | Source lines | Test files | Test lines | Test methods | Resources |
|---|---:|---:|---:|---:|---:|---:|
| `analysis-common` | 578 | 140,036 | 340 | 49,013 | 1,887 | 0.2 MB |
| `analysis-icu` | 26 | 2,598 | 16 | 2,961 | 158 | 0.1 MB |
| `analysis-kuromoji` | 59 | 7,962 | 30 | 4,584 | 198 | 9.2 MB |
| `analysis-morfologik` | 9 | 747 | 3 | 391 | 13 | - |
| `analysis-nori` | 40 | 4,429 | 12 | 1,916 | 76 | 25.0 MB |
| `analysis-opennlp` | 20 | 1,641 | 5 | 1,035 | 33 | - |
| `analysis-phonetic` | 10 | 904 | 8 | 1,004 | 41 | - |
| `analysis-smartcn` | 21 | 2,664 | 2 | 332 | 21 | 6.4 MB |
| `analysis-stempel` | 21 | 3,112 | 4 | 437 | 15 | 2.2 MB |
| `backward-codecs` | 184 | 62,619 | 153 | 32,742 | 226 | - |
| `benchmark` | 128 | 15,486 | 21 | 3,847 | 90 | - |
| `benchmark-jmh` | 41 | 8,334 | 2 | 192 | 5 | - |
| `classification` | 19 | 3,193 | 14 | 2,835 | 43 | - |
| `codecs` | 95 | 28,117 | 27 | 2,401 | 41 | - |
| `core` | 1,224 | 288,558 | 777 | 242,370 | 5,502 | - |
| `core.tests` | 3 | 66 | 5 | 274 | 7 | - |
| `demo` | 20 | 4,416 | 12 | 673 | 23 | - |
| `expressions` | 20 | 4,139 | 14 | 2,648 | 127 | - |
| `facet` | 101 | 18,284 | 42 | 20,613 | 292 | - |
| `grouping` | 34 | 6,100 | 17 | 6,329 | 38 | - |
| `highlighter` | 95 | 14,970 | 40 | 17,048 | 384 | - |
| `join` | 31 | 7,226 | 15 | 7,885 | 81 | - |
| `luke` | 163 | 22,258 | 13 | 1,978 | 97 | 0.2 MB |
| `memory` | 3 | 2,454 | 3 | 2,066 | 42 | - |
| `misc` | 39 | 6,336 | 22 | 4,603 | 76 | - |
| `monitor` | 41 | 5,421 | 37 | 4,290 | 147 | - |
| `queries` | 165 | 23,238 | 60 | 14,623 | 464 | - |
| `queryparser` | 250 | 31,520 | 44 | 10,106 | 375 | - |
| `replicator` | 13 | 2,439 | 11 | 5,223 | 15 | - |
| `sandbox` | 131 | 23,577 | 37 | 14,363 | 239 | - |
| `spatial-extras` | 76 | 12,426 | 35 | 5,391 | 83 | - |
| `spatial-test-fixtures` | 2 | 1,152 | 0 | 0 | 0 | - |
| `spatial3d` | 106 | 28,937 | 20 | 10,392 | 178 | - |
| `suggest` | 81 | 14,304 | 35 | 13,152 | 236 | - |
| `test-framework` | 237 | 83,336 | 55 | 5,928 | 188 | 10.1 MB |
| **Total** | **4,086** | **882,999** | **1,931** | **493,645** | **11,441** | **53.4 MB** |
<!-- generated:lucene-sizes:end -->

Three more directories hold only tests: `analysis.tests`, `analysis/morfologik.tests`, and
`distribution.tests`. They add 11 test files.

## Adapted modules

The following table states the form that each adapted module takes and where its boundary
lies. D03 names all of them except two, which follow the same reasoning:
`analysis-phonetic` wraps a Java library, and `spatial-test-fixtures` is test support
(P02).

| Module | What Lucene ships | What ruscene delivers | Boundary |
|---|---|---|---|
| `demo` | 16 types: two programs that index and search files, 11 facet examples, and three types of a vector-search demo | The same programs as runnable examples | The examples use only the public API of the workspace. |
| `test-framework` | 211 types of test support | A test-support crate. [Tool functions](#tool-functions) lists what it contains. | JUnit rules and the randomized-testing runner are replaced by a seeded test harness. |
| `luke` | A desktop index browser: 41 types of model code and 91 types of application and interface code | A command-line tool with the functions of the model code | No desktop interface (D03). The command names are open (O10). |
| `expressions` | A compiler from a JavaScript-like expression language to JVM bytecode | The same language, the same functions, and the same results, evaluated by an interpreter | No bytecode generation. Parity is on values and on the speed gate. |
| `analysis-kuromoji`, `analysis-nori`, `analysis-smartcn`, `analysis-stempel` | Analyzers with compiled dictionaries: 9.2 MB, 25.0 MB, 6.4 MB, and 2.2 MB of resources | Ports that read the dictionary files Lucene ships | The dictionaries are not rebuilt from their sources. User dictionaries are in scope. |
| `analysis-morfologik` | A wrapper around the Morfologik stemming library and its Polish and Ukrainian dictionaries | A port that includes the dictionary lookup of Morfologik | Lucene imports 6 Morfologik types. Only their behaviour is rebuilt. |
| `analysis-icu` | Wrappers around 16 ICU4J types: normalization, transliteration, collation, rule-based break iteration, script detection | The same analysis components with the same output | The approach is open (O03). |
| `analysis-opennlp` | Wrappers around 18 OpenNLP types: sentence detection, tokenization, tagging, chunking, lemmatization, name finding | The same analysis components, with a runtime that loads OpenNLP models and applies them | No training (O04). |
| `analysis-phonetic` | Wrappers around 14 Commons Codec types | A port that includes the encoders | Already present in ruscene at the baseline. |
| `spatial-extras` | Spatial strategies built on 15 Spatial4j types and 5 S2 types | A port that includes the parts of both libraries it uses | Scope is what `spatial-extras` reaches (O05). |
| `benchmark` | A benchmark runner driven by algorithm files, with 55 task types and 35 content-feed types, and a TREC quality package | A command-line runner that executes the same algorithm files | It is a tool. It does not replace the benchmark method of [docs/benchmarks.md](../docs/benchmarks.md). |
| `benchmark-jmh` | 38 JMH micro-benchmarks | Micro-benchmarks of the same kernels | The JMH report format is not reproduced. |
| `spatial-test-fixtures` | Random geometry generators | Part of the test-support crate | - |

## Tool functions

The tool modules have no rows in the feature ledger. Their scope is the following list of
functions.

**Test support** (`test-framework`):

- **Storage**: a directory wrapper that injects I/O errors, simulates a crash that loses
  unsynced data, fills the disk, throttles, and tracks open files; file-system fault
  simulation for handle limits, leaked handles, delayed deletion, and shuffled listings;
  a conformance suite that any directory implementation must pass.
- **Indexing**: a writer wrapper that commits, flushes, merges, and wraps readers at
  random; a conformance suite for each codec format; an asserting codec that checks how
  formats are called; a codec that fails at random.
- **Search**: hit checkers, query checkers, and asserting wrappers that verify the
  contracts of iterators, scorers, and collectors.
- **Analysis**: a token-stream checker for offsets, positions, and reuse; mock analyzers,
  tokenizers, and filters; canned token streams and graphs.
- **Data**: seeded random text, documents, geometries, and vectors; a line-file document
  source.
- **Harness**: seed handling, and a failure message that tells how to reproduce the run.

**Index inspector** (`luke`):

- **Overview**: index statistics, fields, and top terms.
- **Documents**: browse documents, terms, postings, term vectors, and doc values.
- **Search**: parse a query with a parser configuration, choose a similarity, run
  more-like-this, and page through results.
- **Commits**: list commit points, segments, and files.
- **Analysis**: run an analyzer or a custom analysis chain on text, step by step.
- **Tools**: check and repair an index, force a merge, add a document, delete by query,
  create an index, and export terms.

**Benchmark runner** (`benchmark`):

- Parse and run algorithm files with task sequences, rounds, rates, and parallelism.
- Tasks to create, open, and close indices, readers, and taxonomies; to add and update
  documents; to commit, flush, merge, and roll back; to search with sorting, collectors,
  highlighting, and field loading; to open near-real-time readers; and to report.
- Content feeds for line files, directories, and the standard collections.
- The quality package: TREC topics, judgments, and quality statistics.

**Micro-benchmarks** (`benchmark-jmh`): one benchmark per upstream class, for example
postings advance, group-varint decoding, doc-values bulk decoding, vector distance, and
expression evaluation.

**Examples** (`demo`): one example per upstream program.

## Java mechanisms

Lucene relies on mechanisms of the Java platform. The following table names what ruscene
uses instead. The numbers count the files that import the mechanism.

| Java mechanism | Use in Lucene | Replacement in ruscene |
|---|---|---|
| Service loading from the class path (9 files in `core`, service files in 15 modules) | Finding codecs, per-field formats, analysis factories, and sort-field providers by name | Registries by name. Each crate registers its components, and the facade registers all of them. |
| The module system | Packaging and encapsulation | Cargo crates and features |
| The foreign-memory API (15 files in `core`) | Memory-mapped index input | A memory-mapping module, one of the two modules where `unsafe` is allowed (P09) |
| The vector API (7 files in `core`) and the multi-release jar (19 files) | Vector instructions for distances, postings decoding, and doc-values decoding, selected at run time | SIMD kernels with run-time CPU detection and a scalar fallback |
| The attribute model with reflection | What a token carries | A token model with the same attributes |
| Resources on the class path | Stop-word lists, dictionaries, rule files | Embedded data, and a loader for user files |
| The default locale | Formatting and case mapping | Locale-independent functions, with an explicit locale where Lucene takes one |
| Thread-local storage | Reuse of analysis chains and reader clones | Explicit per-thread handles |
| Reference counting with `incRef` and `decRef` | Reader lifetime | Ownership and shared pointers. An explicit close remains where files must be released. |
| Exceptions | Failure signalling | A typed error (P13) |
| `InfoStream` | Diagnostics of the writer and the merges | An injectable sink with the same component names |
| System properties | Tuning | Configuration values |

## JDK behaviour

Some Lucene features inherit their behaviour from JDK classes. ruscene must reproduce
that behaviour, because results are compared with the reference. The following table
lists the JDK APIs and the number of source files that import each.

| JDK API | Importing files | What depends on it |
|---|---|---|
| `java.text.BreakIterator` | `highlighter` 8, `analysis-common` 3, `analysis-smartcn` 1, `analysis-opennlp` 1 | Sentence and word boundaries of highlight fragments; Thai tokenization |
| `java.text.Collator` | `analysis-common` 4 | Collation keys |
| `java.util.regex` | `analysis-common` 19, `core` 6, `queryparser` 3, `analysis-phonetic` 2, `analysis-kuromoji` 1, `analysis-morfologik` 1 | Pattern tokenizers and filters: the Java dialect of regular expressions |
| `java.text` number and date formats | `core` 9, `analysis-common` 9, `queryparser` 7, `spatial-extras` 5, `expressions` 4, `codecs` 4 | Date and number parsing and printing |
| `java.util.zip` | `core` 7, `backward-codecs` 2, `misc` 1, `analysis-common` 1 | DEFLATE streams and CRC-32 checksums |
| `java.text.Normalizer` | `analysis-kuromoji` 1, `analysis-nori` 1 | Unicode normalization |
| XML parsing | `queryparser` 26, `analysis-common` 4 | The XML query parser; hyphenation pattern files |
| `java.math` | `core` 4, `codecs` 2, `sandbox` 1, `analysis-kuromoji` 1, `analysis-nori` 1 | Arbitrary-precision points and number parsing |

Three more behaviours have no import to count:

- **Unicode tables.** Character classes follow the Unicode version of the generated
  tokenizers and of the JDK that produced the fixtures. `analysis-common` records Unicode
  16.0 in its `UnicodeProps` class.
- **Number rendering.** Scores in explanations and boosts in query strings print as Java
  prints floating-point numbers.
- **Unordered maps.** Lucene writes some maps, such as segment diagnostics, in the
  iteration order of a Java hash map. That order is not stable, so interchange tests
  compare those maps as sets.

## Third-party libraries

The following table lists the libraries that Lucene's ported modules wrap.

| Library | Version | Used by | Types Lucene imports | ruscene approach |
|---|---|---|---:|---|
| ICU4J | 77.1 | `analysis-icu` | 16 | Open (O03) |
| Apache OpenNLP | 2.5.10 | `analysis-opennlp` | 18 | A model runtime, no training (O04) |
| Morfologik stemming, with its Polish and Ukrainian dictionaries | 2.1.9, 2.1.9, 4.9.1 | `analysis-morfologik` | 6 | Port the dictionary lookup |
| Apache Commons Codec | 1.17.2 | `analysis-phonetic` | 14 | Port the encoders. Present at the baseline. |
| Spatial4j | 0.8 | `spatial-extras` (58 files) | 15 | Port what is used (O05) |
| S2 geometry | 1.0.0 | `spatial-extras` (4 files) | 5 | Port what is used (O05) |
| ANTLR runtime | 4.13.2 | `expressions` (8 files) | 28 | A parser for the same grammar |
| ASM | 9.6 | `expressions` (1 file) | 8 | Not needed: the interpreter replaces bytecode (D03) |
| JMH | 1.37 | `benchmark-jmh` | - | A Rust benchmark harness |
| randomizedtesting | 2.9.2 | `test-framework` | - | A seeded harness in the test-support crate |

Lucene's `NOTICE.txt` states the licence of each library and of each dictionary. ruscene
copies the notices of the data it redistributes (P16, O11).

## Generated sources and data

Part of Lucene's source is generated. ruscene ports the behaviour of the generated code
and records where it came from.

| Generator | Generated files in the reference | Examples |
|---|---:|---|
| JFlex | 5 | `StandardTokenizerImpl`, `ClassicTokenizerImpl`, `UAX29URLEmailTokenizerImpl`, `WikipediaTokenizerImpl`, `HTMLStripCharFilter` |
| The Snowball compiler | 30 | The stemmers in `org.tartarus.snowball.ext` |
| JavaCC | 18 | The classic, surround, and flexible query parsers |
| ANTLR | 4 | The expression grammar |
| Python scripts | 13 scripts | `gen_ForUtil.py`, `gen_BulkOperation.py`, `gen_Packed64SingleBlock.py`, `UTF32ToUTF8.py` |

In total 49 Java files carry a "DO NOT EDIT" marker: 30 in `core`, 10 in
`backward-codecs`, 5 in `analysis-common`, and 4 in `expressions`.

ruscene already translates the Snowball stemmers with a small translator under
`tools/snowball`. The same approach applies wherever generated code is large and regular.

## Not ported

The following parts of the Lucene repository are outside the port:

- `core.tests`, which tests the Java module system.
- `distribution`, `distribution.tests`, and `documentation`, which package and document
  the Java release.
- The Gradle build, `build-tools`, and `dev-tools`.
- The desktop interface of `luke`.

## Scope edges

- **Deprecated APIs** are in scope at the lowest priority (P23).
- **Experimental modules.** `sandbox` is ported as it stands in 10.6.0. Its features carry
  no stability promise in Lucene, and none in ruscene.
- **Direct I/O.** `misc` contains a directory that bypasses the page cache. It is in scope
  on Linux only.
- **Windows.** Lucene supports Windows. ruscene does not gate on it (P11, O07).
- **Rust-only items.** ruscene may offer what Lucene does not, such as an in-memory
  directory with a different name. Such items are listed in the extras register (P21).
