# Technical references

Status: draft 1, 2026-12-02.

This document lists the sources that define or explain the behaviour ruscene must
reproduce, and the material behind the design. Paths were checked against the tag
`releases/lucene/10.6.0` on 2026-12-02. Artifact names were checked against Maven Central
on the same day.

## Reference implementation

The reference is Apache Lucene 10.6.0: repository `apache/lucene`, tag
`releases/lucene/10.6.0`, licensed under Apache-2.0. The tables below point to the sources
worth reading for each part of the engine. They are references for behaviour, not
templates for structure (D01).

All paths in this section are relative to `lucene/core/src/java/org/apache/lucene/`.

### File formats and codecs

| Topic | Path |
|---|---|
| Overview of every file of the default codec | `codecs/lucene104/package-info.java` |
| The default codec and its stored-fields mode | `codecs/lucene104/Lucene104Codec.java` |
| Headers, footers, and checksums | `codecs/CodecUtil.java` |
| File names, segment suffixes, and generations | `index/IndexFileNames.java` |
| Commit point | `index/SegmentInfos.java` |
| Segment info and field infos | `codecs/lucene99/Lucene99SegmentInfoFormat.java`, `codecs/lucene94/Lucene94FieldInfosFormat.java` |
| Per-field formats and their file suffixes | `codecs/perfield/PerFieldPostingsFormat.java`, `codecs/perfield/PerFieldDocValuesFormat.java`, `codecs/perfield/PerFieldKnnVectorsFormat.java` |
| Compound files | `codecs/lucene90/Lucene90CompoundFormat.java` |
| Postings, with the block coders and their generator | `codecs/lucene104/Lucene104PostingsFormat.java`, `codecs/lucene104/ForUtil.java`, `codecs/lucene104/PForUtil.java`, `codecs/lucene104/gen_ForUtil.py` |
| Terms dictionary | `codecs/lucene103/blocktree/` |
| Stored fields and term vectors | `codecs/lucene90/Lucene90StoredFieldsFormat.java`, `codecs/lucene90/Lucene90TermVectorsFormat.java`, `codecs/lucene90/compressing/` |
| Doc values, norms, and the document-set encoding they share | `codecs/lucene90/Lucene90DocValuesFormat.java`, `codecs/lucene90/Lucene90NormsFormat.java`, `codecs/lucene90/IndexedDISI.java` |
| Points | `codecs/lucene90/Lucene90PointsFormat.java`, `util/bkd/` |
| Live documents | `codecs/lucene90/Lucene90LiveDocsFormat.java` |
| Vectors: flat, HNSW, and quantized | `codecs/lucene99/Lucene99FlatVectorsFormat.java`, `codecs/lucene99/Lucene99HnswVectorsFormat.java`, `codecs/lucene104/Lucene104ScalarQuantizedVectorsFormat.java`, `util/quantization/` |
| The index checker | `index/CheckIndex.java` |
| The oldest release whose indices open | `util/Version.java`, constant `MIN_SUPPORTED_MAJOR` |

### Storage

| Topic | Path |
|---|---|
| The storage contract | `store/Directory.java` |
| Memory-mapped and positional-read directories | `store/MMapDirectory.java`, `store/NIOFSDirectory.java` |
| Read hints | `store/IOContext.java`, `store/ReadAdvice.java` |
| The default lock | `store/NativeFSLockFactory.java` |

The memory-segment inputs that back `MMapDirectory` are in `lucene/core/src/java21/`,
under `org/apache/lucene/store/`.

### Writing

| Topic | Path |
|---|---|
| The writer and its configuration | `index/IndexWriter.java`, `index/IndexWriterConfig.java` |
| Per-thread buffers and flush control | `index/DocumentsWriter.java`, `index/DocumentsWriterPerThread.java`, `index/DocumentsWriterFlushControl.java` |
| How deletes are ordered against adds | `index/DocumentsWriterDeleteQueue.java` |
| From a document to index structures | `index/IndexingChain.java`, `util/BytesRefHash.java` |
| File lifetime and deletion policies | `index/IndexFileDeleter.java` |
| Merge selection and scheduling | `index/TieredMergePolicy.java`, `index/ConcurrentMergeScheduler.java` |
| Merge execution | `index/SegmentMerger.java` |

### Reading

| Topic | Path |
|---|---|
| Opening and reopening a reader | `index/DirectoryReader.java`, `index/StandardDirectoryReader.java` |
| What a segment shares between reopened readers | `index/SegmentReader.java`, `index/SegmentCoreReaders.java` |
| Index-wide ordinals | `index/OrdinalMap.java` |
| Overview of the index API | `index/package-info.java` |

### Searching

| Topic | Path |
|---|---|
| Overview of search and scoring | `search/package-info.java` |
| The searcher, slices, and timeouts | `search/IndexSearcher.java` |
| The matching interfaces | `search/Weight.java`, `search/Scorer.java`, `search/DocIdSetIterator.java`, `search/TwoPhaseIterator.java` |
| Score bounds | `index/Impacts.java`, `search/ImpactsDISI.java` |
| Pruning | `search/WANDScorer.java`, `search/MaxScoreBulkScorer.java`, `search/BlockMaxConjunctionScorer.java` |
| How a boolean query picks its scorer | `search/BooleanWeight.java`, `search/BooleanScorerSupplier.java` |
| Top documents by score and by sort | `search/TopScoreDocCollector.java`, `search/TopFieldCollector.java`, `search/Sort.java`, `search/TotalHits.java` |
| The query cache | `search/LRUQueryCache.java` |
| The default similarity | `search/similarities/BM25Similarity.java` |
| Vector queries | `search/KnnFloatVectorQuery.java`, `util/hnsw/HnswGraphSearcher.java`, `util/hnsw/FilteredHnswGraphSearcher.java` |

### Utilities

| Topic | Path |
|---|---|
| FSTs | `util/fst/`, starting at `util/fst/FSTCompiler.java` |
| Automata and Levenshtein automata | `util/automaton/`, `util/automaton/LevenshteinAutomata.java` |
| Packed integers and monotonic sequences | `util/packed/`, `util/packed/DirectMonotonicWriter.java` |
| Group-varint | `util/GroupVIntUtil.java` |
| LZ4 | `util/compress/LZ4.java` |
| HNSW graph construction | `util/hnsw/HnswGraphBuilder.java` |
| Vector distances, scalar and with vector instructions | `util/VectorUtil.java`, `internal/vectorization/`, and `lucene/core/src/java21/org/apache/lucene/internal/vectorization/` |
| Geometry and tessellation | `geo/`, `geo/Tessellator.java`, `document/LatLonPoint.java` |

### Analysis and the other modules

Paths in the following table are relative to `lucene/`.

| Topic | Path |
|---|---|
| The token stream contract | `core/src/java/org/apache/lucene/analysis/TokenStream.java` |
| The standard tokenizer grammar | `core/src/java/org/apache/lucene/analysis/standard/StandardTokenizerImpl.jflex` |
| Analysis chains built from names | `analysis/common/src/java/org/apache/lucene/analysis/custom/CustomAnalyzer.java` |
| Names of the analysis components | `analysis/common/src/resources/META-INF/services/` |
| Names of codecs, formats, and sort-field providers | `core/src/resources/META-INF/services/` |
| Snowball stemmers | `analysis/common/src/java/org/tartarus/snowball/` |
| Hunspell | `analysis/common/src/java/org/apache/lucene/analysis/hunspell/Dictionary.java` |
| Japanese and Korean tokenizers | `analysis/kuromoji/src/java/org/apache/lucene/analysis/ja/JapaneseTokenizer.java`, `analysis/nori/src/java/org/apache/lucene/analysis/ko/KoreanTokenizer.java` |
| The classic query parser grammar | `queryparser/src/java/org/apache/lucene/queryparser/classic/QueryParser.jj` |
| The expression grammar | `expressions/src/java/org/apache/lucene/expressions/js/Javascript.g4` |
| The unified highlighter | `highlighter/src/java/org/apache/lucene/search/uhighlight/UnifiedHighlighter.java` |
| Block joins | `join/src/java/org/apache/lucene/search/join/ToParentBlockJoinQuery.java` |
| The taxonomy index | `facet/src/java/org/apache/lucene/facet/taxonomy/directory/DirectoryTaxonomyWriter.java` |
| Completion postings | `suggest/src/java/org/apache/lucene/search/suggest/document/CompletionPostingsFormat.java` |
| Prefix trees and shapes on the sphere | `spatial-extras/src/java/org/apache/lucene/spatial/prefix/`, `spatial3d/src/java/org/apache/lucene/spatial3d/geom/` |
| Formats of earlier releases | `backward-codecs/src/java/org/apache/lucene/backward_codecs/` |
| The text codec | `codecs/src/java/org/apache/lucene/codecs/simpletext/` |
| Near-real-time replication | `replicator/src/java/org/apache/lucene/replicator/nrt/` |
| The direct I/O directory | `misc/src/java/org/apache/lucene/misc/store/DirectIODirectory.java` |
| The model layer of Luke | `luke/src/java/org/apache/lucene/luke/models/` |
| Micro-benchmarks | `benchmark-jmh/src/java/org/apache/lucene/benchmark/jmh/` |

## Lucene's own documentation

The following documents of the Lucene repository state intent that the code alone does
not:

| Document | Content |
|---|---|
| `dev-docs/file-formats.md` | The design rules of Lucene's file formats: little heap, few options, metadata split from data |
| `lucene/MIGRATE.md` | API and behaviour changes between major versions |
| `lucene/CHANGES.txt` | Every change, by release |
| `help/jmh.md` | How the micro-benchmarks run |
| `help/regeneration.md` | How the generated sources are regenerated |
| `gradle/libs.versions.toml` | The version of every library Lucene uses |
| `NOTICE.txt` | The licences of the bundled libraries, dictionaries, and data |

## Binaries

Oracles and the interchange suite run the released jars. The group is `org.apache.lucene`
and the version is `10.6.0`. On 2026-12-02 Maven Central served a jar for each of the
following 33 artifacts:

- `lucene-core`, `lucene-backward-codecs`, `lucene-codecs`, `lucene-test-framework`
- `lucene-analysis-common`, `lucene-analysis-icu`, `lucene-analysis-kuromoji`,
  `lucene-analysis-morfologik`, `lucene-analysis-nori`, `lucene-analysis-opennlp`,
  `lucene-analysis-phonetic`, `lucene-analysis-smartcn`, `lucene-analysis-stempel`
- `lucene-queries`, `lucene-queryparser`, `lucene-highlighter`, `lucene-join`,
  `lucene-grouping`, `lucene-suggest`, `lucene-facet`, `lucene-memory`, `lucene-misc`,
  `lucene-sandbox`, `lucene-monitor`, `lucene-classification`, `lucene-expressions`,
  `lucene-replicator`
- `lucene-spatial3d`, `lucene-spatial-extras`
- `lucene-demo`, `lucene-luke`, `lucene-benchmark`, `lucene-benchmark-jmh`

It served none for `lucene-spatial-test-fixtures`. That module is built from source when
an oracle needs it.

## Test resources of the reference

The conformance suites reuse data that Lucene ships for its own tests. The following
table lists it. Paths are relative to `lucene/`.

| Resource | Path | Content | Used by |
|---|---|---|---|
| Indices of earlier releases | `backward-codecs/src/test/org/apache/lucene/backward_index/` | 415 zipped indices. 125 are of supported releases: plain, sorted, with doc-values updates, with quantized vectors. 290 are of releases that 10.6.0 must reject. | Part 4 of the interchange suite |
| Line-file corpus | `test-framework/src/resources/org/apache/lucene/tests/util/europarl.lines.txt.gz` | One document per line, from the Europarl corpus | Differential search, analysis conformance |
| Hunspell dictionaries | `analysis/common/src/test/org/apache/lucene/analysis/hunspell/` | 97 affix files, 86 word lists, and the files of expected results beside them | A-04 |
| OpenNLP models | `analysis/opennlp/src/test-files/` | Six small English models and a lemma dictionary | A-12 |
| Algorithm files | `benchmark/conf/` | 34 files | T-04 |

Lucene's test framework is the model for the test-support crate. The following classes
state what each tool must do. Paths are relative to
`lucene/test-framework/src/java/org/apache/lucene/tests/`.

| Tool | Path |
|---|---|
| Fault-injecting directory | `store/MockDirectoryWrapper.java` |
| Directory conformance suite | `store/BaseDirectoryTestCase.java` |
| Format conformance suites | `index/BaseIndexFileFormatTestCase.java` and its subclasses |
| Randomized writer | `index/RandomIndexWriter.java` |
| Asserting codec | `codecs/asserting/AssertingCodec.java` |
| Token-stream checker | `analysis/BaseTokenStreamTestCase.java` |
| Hit and query checkers | `search/CheckHits.java`, `search/QueryUtils.java` |
| Line-file document source | `util/LineFileDocs.java` |
| Seeds and reproduction messages | `util/LuceneTestCase.java` |

## Libraries that Lucene wraps

The following table lists the libraries behind the adapted modules, with the versions
Lucene 10.6.0 pins. [specs/02-scope.md](../specs/02-scope.md#third-party-libraries)
states what ruscene does with each.

| Library | Version | Upstream project |
|---|---|---|
| ICU4J | 77.1 | The Unicode Consortium's ICU project |
| Apache OpenNLP | 2.5.10 | The Apache OpenNLP project |
| Morfologik stemming, and the Ukrainian dictionary | 2.1.9 and 4.9.1 | `morfologik/morfologik-stemming` |
| Apache Commons Codec | 1.17.2 | The Apache Commons project |
| Spatial4j | 0.8 | `locationtech/spatial4j` |
| S2 geometry | 1.0.0 | The Java edition of the S2 geometry library, artifact `io.sgr:s2-geometry-library-java` |
| ANTLR | 4.13.2 | The ANTLR project |
| ASM | 9.6 | The OW2 ASM project |
| JMH | 1.37 | The OpenJDK code tools project |
| randomizedtesting | 2.9.2 | `randomizedtesting/randomizedtesting` |

Lucene generates part of its sources with the following tools. The generated behaviour is
in scope. The tools are not.

| Tool | Version | Generates |
|---|---|---|
| JFlex | 1.8.2 | Five tokenizers and character filters |
| JavaCC | 7.0.12 | The classic, surround, and flexible query parsers |
| ANTLR | 4.13.2 | The expression parser |
| The Snowball compiler | Revision `34f3612e` of `snowballstem/snowball`, recorded in `lucene/analysis/common/build.gradle` | The Snowball stemmers |

## Downstream contract

rucene-search states what it needs from ruscene. The following files of
`vitorecomp/rucene-search` are inputs of this specification:

| File | Content |
|---|---|
| `specs/05-engine-contract.md` | The contract levels L0 to L5 and the general requirements G1 to G14 |
| `specs/04-lucene-map.md` | Which Lucene types its reference imports, by module |
| `specs/data/lucene-usage.tsv` | The same, as data. This repository keeps the columns the ledger tool needs in `specs/data/rucene-search-levels.tsv`. |
| `docs/benchmarks.md` | The limits and the engine tasks that [benchmarks.md](benchmarks.md) follows |

## Benchmarks

| Item | Source |
|---|---|
| Lucene's benchmark runner and its algorithm files | The `benchmark` module of the reference |
| Lucene's micro-benchmarks | The `benchmark-jmh` module of the reference |
| The benchmark suite behind Lucene's nightly benchmarks | `mikemccand/luceneutil` |
| Corpora and limits shared with the server benchmarks | rucene-search, `docs/benchmarks.md` |

[benchmarks.md](benchmarks.md) defines how ruscene uses them.

## Algorithms and papers

The following table lists the publications behind the engine. Where Lucene's source cites
a paper, the table cites the same one.

| Topic | Reference |
|---|---|
| BM25 scoring | Robertson and Zaragoza, "The Probabilistic Relevance Framework: BM25 and Beyond", 2009 |
| Dynamic pruning | Turtle and Flood, "Query Evaluation: Strategies and Optimizations", 1995; Broder et al., "Efficient Query Evaluation Using a Two-Level Retrieval Process", CIKM 2003; Ding and Suel, "Faster Top-k Document Retrieval Using Block-Max Indexes", SIGIR 2011 |
| Pruning as Lucene implements it | Grand, Muir, Ferenczi, and Lin, "From MAXSCORE to Block-Max WAND: The Story of How Lucene Significantly Improved Query Evaluation Performance", ECIR 2020 |
| Block compression of integers | Zukowski, Héman, Nes, and Boncz, "Super-Scalar RAM-CPU Cache Compression", ICDE 2006 |
| Compressed document sets | Chambi, Lemire, Kaser, and Godin, "Better Bitmap Performance with Roaring Bitmaps", 2016 |
| Construction of minimal transducers | Mihov and Maurel, "Direct Construction of Minimal Acyclic Subsequential Transducers", CIAA 2000 |
| Fuzzy matching | Schulz and Mihov, "Fast String Correction with Levenshtein Automata", 2002 |
| Point trees | Procopiuc, Agarwal, Arge, and Vitter, "Bkd-Tree: A Dynamic Scalable kd-Tree", SSTD 2003 |
| Segment merging | O'Neil, Cheng, Gawlick, and O'Neil, "The Log-Structured Merge-Tree", 1996 |
| Approximate nearest neighbours | Malkov and Yashunin, "Efficient and Robust Approximate Nearest Neighbor Search Using Hierarchical Navigable Small World Graphs", 2016 |
| Filtered graph search | Patel et al., "ACORN: Performant and Predicate-Agnostic Search Over Vector Embeddings and Structured Data", 2024 |
| Vector quantization | Aguerrebere et al., "Similarity Search in the Blink of an Eye with Compressed Indices", 2023; Guo et al., "Accelerating Large-Scale Inference with Anisotropic Vector Quantization", 2019; Gao et al., "Practical and Asymptotically Optimal Quantization of High-Dimensional Vectors in Euclidean Space for Approximate Nearest Neighbor Search", 2024 |
| Stemming | Porter, "Snowball: A Language for Stemming Algorithms", 2001; Krovetz, "Viewing Morphology as an Inference Process", SIGIR 1993 |
| Polygon tessellation | The earcut algorithm of Mapbox, which Lucene's `Tessellator` adapts |

## Standards and formats

| Topic | Reference |
|---|---|
| Word and sentence boundaries | Unicode Standard Annex 29, "Unicode Text Segmentation" |
| Normalization | Unicode Standard Annex 15, "Unicode Normalization Forms" |
| Collation | Unicode Technical Standard 10, "Unicode Collation Algorithm" |
| DEFLATE and zlib streams | RFC 1951, RFC 1950 |
| CRC-32 | The polynomial of RFC 1952, section 8 |
| LZ4 | The LZ4 block format description. Lucene's encoder is its own, so identical bytes need a port of `util/compress/LZ4.java`. |
| Floating-point numbers | IEEE 754. Scores are 32-bit values. |
| Geometry text formats | OGC Well-Known Text; RFC 7946, GeoJSON |
| Spelling dictionaries | The Hunspell affix file format |
| Japanese and Korean dictionaries | The compiled `.dat` files that Lucene builds from MeCab dictionaries. Their readers are in `lucene/analysis/kuromoji/src/java/org/apache/lucene/analysis/ja/dict/` and in the matching package of `nori`. |

## Rust ecosystem candidates

The following crates are candidates. The package named in the last column selects and
pins each one, and adds it to the dependency allow-list (P10). Versions are not fixed
here.

| Purpose | Candidates | Selected in |
|---|---|---|
| Memory mapping | `memmap2` | E1-01 |
| Positional reads, sync, file locks, read advice | `rustix`, `libc` | E1-01 |
| CRC-32 | `crc32fast`, a dependency today | - |
| Error definitions | `thiserror`, a dependency today | - |
| DEFLATE | `flate2` with `miniz_oxide` | E1-04 |
| Unicode normalization, collation, segmentation, and properties | The ICU4X crates | A-11, Q-03 |
| Regular expressions | `regex`, `fancy-regex` | A-02 |
| XML parsing | `quick-xml` | Q-02 |
| Property tests, fuzzing, micro-benchmarks | `proptest`, `cargo-fuzz`, `criterion` | E0-08, E0-10, T-05 |
| Reading zipped test indices | `zip`, for tests only | E0-04 |

Three kinds of crate are not candidates:

- **General LZ4 crates.** Their output is valid but differs from Lucene's bytes (P05).
- **Bindings to C, C++, or a JVM** in default features (P10).
- **Crates that start threads of their own** inside the library (P14).

Every dependency must carry a licence compatible with Apache-2.0.

## Other ports and search libraries in Rust

The following projects are useful reading. The first two were surveyed for rucene-search
on 2026-12-01, and the figures are from that survey.

| Project | Licence | State when surveyed | Worth reading for |
|---|---|---|---|
| `zhihu/rucene` | Apache-2.0 | A port of Lucene 6.2.1 with about 108,000 lines. Last commit in November 2020. It needs a nightly toolchain of 2020. | A complete concurrent write path in Rust: per-thread buffers, deletes, near-real-time readers, tiered merges |
| `toddfeak/bearing` | Apache-2.0 | A port of Lucene 10.3.2 with about 69,000 lines, in alpha, on stable Rust | Index files that Java Lucene reads, and how the project tests that |
| `quickwit-oss/tantivy` | MIT | A search library with its own index format | Rust idioms for postings, skipping, and collectors. Its formats are not Lucene's. |

None of them replaces the reference. Behaviour comes from Lucene 10.6.0 only.

## Licensing notes

- Lucene is licensed under Apache-2.0, and ruscene is licensed under Apache-2.0 (I05).
- Lucene's `NOTICE.txt` lists code and data under other terms that Lucene bundles: the
  Snowball stemmers, the dictionaries of the Japanese, Korean, Chinese, and Polish
  analyzers, and others. Data that ruscene redistributes keeps its notice (P16, O11).
- A wrapped library that ruscene ports instead of linking keeps its own licence and
  notice: Commons Codec, Morfologik, Spatial4j, S2, and Mapbox's earcut.
- ruscene is a port of Apache Lucene. It is not affiliated with the Apache Software
  Foundation. "Apache Lucene" is a trademark of that foundation.
