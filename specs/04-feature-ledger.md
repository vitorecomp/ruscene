# Feature ledger

Status: draft 1, 2026-12-02.

<!-- generated:revision:begin -->
The generated tables and the data files describe ruscene at revision `19d6366` and
Lucene 10.6.0.
<!-- generated:revision:end -->

ruscene is complete when every Lucene feature exists and behaves like Java Lucene (D01).
Lucene publishes no list of its features. This document defines one, derives it from the
reference by rule (P03), and states how each row is counted. The list is the **feature
ledger**: [`data/feature-ledger.tsv`](data/feature-ledger.tsv).

## What a feature is

A feature is a unit of Lucene behaviour that a user of the library can observe. The ledger
has four kinds of rows:

| Kind | A row is | Example | Done when |
|---|---|---|---|
| `type` | A public, concrete class of a behaviour family | `PhraseQuery`, `ASCIIFoldingFilter`, `BM25Similarity` | An oracle shows that ruscene gives the same results for the behaviour the class provides. |
| `extension` | A public abstract class or interface of a behaviour family | `Query`, `Collector`, `Directory` | An oracle in which both sides implement the same small extension shows that the engine treats the two alike (R-E1). |
| `name` | A component that Lucene loads by name | The token filter `lowercase`, the codec `Lucene104` | The name resolves in ruscene, and the component behind it is verified. |
| `operation` | A public method of a hub type | `IndexWriter.forceMerge`, `IndexSearcher.searchAfter` | An oracle or an interchange test exercises the operation and matches the reference. |

A row names a Lucene class only to identify the behaviour. ruscene may provide the
behaviour through a type with another name, a function, or a module (D01).

## How the ledger is derived

`specs/tools/lucene_ledger.py` reads the source of the reference and gives every top-level
type one **role**. The following table counts the roles.

<!-- generated:ledger-roles:begin -->
| Role | Types | Meaning |
|---|---:|---|
| `type` | 1,152 | Feature: a concrete class of a behaviour family |
| `extension` | 333 | Feature: an abstract class or interface of a behaviour family |
| `hub` | 13 | Hub: its public methods are features |
| `name` | 165 | Analysis factory: covered by the component name it registers |
| `support` | 857 | Public plumbing: no obligation of its own |
| `internal` | 683 | Not public, or in an `internal` package: no obligation |
| `tool` | 521 | Part of a tool or test module: scoped by function in the scope document |
| **Total** | **3,724** | |
<!-- generated:ledger-roles:end -->

The rules are:

1. A type in a tool module is `tool`. [02-scope.md](02-scope.md#tool-functions) scopes
   those modules by function.
2. A type that is not public, or that lives in an `internal` package, is `internal`.
3. Thirteen types are **hubs**. Each of their public methods becomes an `operation` row.
4. A concrete analysis factory is covered by the name it registers.
5. A type belongs to a **behaviour family** by its name and package: a class whose name
   ends in `Query` is a query, a class in an analysis package whose name ends in `Filter`
   is a token filter, and so on. A concrete family member is a `type` row, and an abstract
   one is an `extension` row. Token attributes are the exception. Lucene models them as
   interfaces, and the ledger counts them as `type` rows, because what a user observes is
   the value that a token carries.
6. Every other public type is `support`: buffers, iterators, builders, readers and writers
   of a format, exceptions, and utilities. Support types carry no obligation of their own.
   Their behaviour is exercised through the features that use them.

The rules are in the tool, in `family_of`, `classify`, and `HUBS`. They are heuristics.
Work package E0-07 audits them and records corrections in an overrides file, so that a
user-facing class that the rules call `support` becomes a feature, and the reverse. The
audit also decides which abstract types are real extension points. An abstract class that
users are not meant to implement becomes `support`.

Components registered by name come from Lucene's service files.
[`data/lucene-names.tsv`](data/lucene-names.tsv) lists them.

## Totals

<!-- generated:ledger-totals:begin -->
| Feature kind | Features | With a namesake in ruscene | Verified |
|---|---:|---:|---:|
| Concrete types of behaviour families | 1,152 | 349 (30%) | 0 |
| Extension points | 333 | 64 (19%) | 0 |
| Components registered by name | 225 | 93 (41%) | 0 |
| Operations of hub types | 350 | 61 (17%) | 0 |
| **Total** | **2,060** | **567 (28%)** | **0** |
<!-- generated:ledger-totals:end -->

The column "with a namesake" counts rows for which ruscene has a type, a module, or a
function of the same name. It is a rough map of where work has started. It is not a
measure of progress, and [03-baseline.md](03-baseline.md#features-with-a-namesake)
explains why. The column "verified" is the measure of progress. It is zero until the
oracle manifest exists.

## States

A ledger row is in one of four states:

| State | Meaning | Set by |
|---|---|---|
| `absent` | ruscene has nothing of that name. | The ledger tool |
| `named` | ruscene has a namesake. Nothing is known about its behaviour. | The ledger tool |
| `verified` | An oracle in the manifest covers the feature and is green in the live CI job. | The ledger tool, from the oracle manifest (P04) |
| `deviation` | The feature differs on purpose, or is replaced, and the deviation register says how. | The ledger tool, from the deviation register |

Today the tool sets only the first two states. Work package E0-07 connects it to the
oracle manifest and to the deviation register.

The tool cannot see a feature that exists under another name. Such a feature stays
`absent` until an oracle covers it, and then becomes `verified` like any other.

## Features by module

<!-- generated:ledger-modules:begin -->
| Lucene module | Types | Extension points | Names | Operations | Features | With a namesake |
|---|---:|---:|---:|---:|---:|---:|
| `analysis-common` | 238 | 9 | 134 | 0 | 381 | 233 (61%) |
| `analysis-icu` | 7 | 0 | 5 | 0 | 12 | 0 (0%) |
| `analysis-kuromoji` | 19 | 0 | 10 | 0 | 29 | 0 (0%) |
| `analysis-morfologik` | 3 | 0 | 1 | 0 | 4 | 0 (0%) |
| `analysis-nori` | 10 | 0 | 4 | 0 | 14 | 0 (0%) |
| `analysis-opennlp` | 4 | 0 | 4 | 0 | 8 | 0 (0%) |
| `analysis-phonetic` | 4 | 0 | 4 | 0 | 8 | 8 (100%) |
| `analysis-smartcn` | 3 | 0 | 1 | 0 | 4 | 0 (0%) |
| `analysis-stempel` | 3 | 0 | 1 | 0 | 4 | 0 (0%) |
| `backward-codecs` | 46 | 0 | 31 | 0 | 77 | 0 (0%) |
| `classification` | 13 | 2 | 0 | 0 | 15 | 0 (0%) |
| `codecs` | 17 | 0 | 8 | 0 | 25 | 0 (0%) |
| `core` | 292 | 154 | 11 | 321 | 778 | 222 (29%) |
| `expressions` | 4 | 2 | 0 | 0 | 6 | 0 (0%) |
| `facet` | 57 | 20 | 0 | 0 | 77 | 6 (8%) |
| `grouping` | 27 | 5 | 0 | 0 | 32 | 4 (12%) |
| `highlighter` | 66 | 19 | 0 | 0 | 85 | 10 (12%) |
| `join` | 14 | 1 | 0 | 0 | 15 | 3 (20%) |
| `memory` | 1 | 0 | 0 | 0 | 1 | 0 (0%) |
| `misc` | 25 | 4 | 0 | 0 | 29 | 1 (3%) |
| `monitor` | 19 | 9 | 0 | 0 | 28 | 1 (4%) |
| `queries` | 70 | 35 | 0 | 29 | 134 | 37 (28%) |
| `queryparser` | 22 | 4 | 0 | 0 | 26 | 2 (8%) |
| `replicator` | 3 | 4 | 0 | 0 | 7 | 1 (14%) |
| `sandbox` | 54 | 13 | 3 | 0 | 70 | 1 (1%) |
| `spatial-extras` | 42 | 17 | 0 | 0 | 59 | 0 (0%) |
| `spatial3d` | 27 | 27 | 0 | 0 | 54 | 0 (0%) |
| `suggest` | 62 | 8 | 8 | 0 | 78 | 38 (49%) |
| **Total** | **1,152** | **333** | **225** | **350** | **2,060** | **567 (28%)** |
<!-- generated:ledger-modules:end -->

## Features by family

The following table groups the ledger by behaviour family. Each family has one way of
being verified, which [07-conformance.md](07-conformance.md#oracle-recipes) describes.

<!-- generated:ledger-families:begin -->
| Family | Features | Types | Extension points | Names | Operations | With a namesake |
|---|---:|---:|---:|---:|---:|---:|
| `analysis-factory` | 166 | 0 | 0 | 166 | 0 | 91 (55%) |
| `analyzer` | 64 | 61 | 3 | 0 | 0 | 23 (36%) |
| `automaton` | 18 | 14 | 4 | 0 | 0 | 6 (33%) |
| `char-filter` | 10 | 8 | 2 | 0 | 0 | 4 (40%) |
| `classification` | 11 | 10 | 1 | 0 | 0 | 0 (0%) |
| `collation` | 2 | 2 | 0 | 0 | 0 | 0 (0%) |
| `collector` | 68 | 49 | 19 | 0 | 0 | 5 (7%) |
| `deletion-policy` | 6 | 5 | 1 | 0 | 0 | 4 (67%) |
| `dictionary` | 8 | 6 | 2 | 0 | 0 | 1 (12%) |
| `directory` | 39 | 12 | 12 | 0 | 15 | 19 (49%) |
| `expression` | 6 | 4 | 2 | 0 | 0 | 0 (0%) |
| `facet` | 68 | 51 | 17 | 0 | 0 | 6 (9%) |
| `field` | 122 | 71 | 16 | 0 | 35 | 27 (22%) |
| `format` | 165 | 92 | 18 | 55 | 0 | 3 (2%) |
| `fst` | 15 | 13 | 2 | 0 | 0 | 7 (47%) |
| `function` | 77 | 48 | 29 | 0 | 0 | 1 (1%) |
| `geometry` | 19 | 15 | 4 | 0 | 0 | 19 (100%) |
| `grouping` | 16 | 14 | 2 | 0 | 0 | 4 (25%) |
| `highlighter` | 84 | 65 | 19 | 0 | 0 | 10 (12%) |
| `hunspell` | 3 | 3 | 0 | 0 | 0 | 1 (33%) |
| `index-access` | 34 | 11 | 23 | 0 | 0 | 10 (29%) |
| `index-reader` | 71 | 10 | 6 | 0 | 55 | 7 (10%) |
| `index-tool` | 26 | 3 | 0 | 0 | 23 | 0 (0%) |
| `index-writer` | 126 | 0 | 0 | 0 | 126 | 15 (12%) |
| `interval` | 34 | 0 | 5 | 0 | 29 | 12 (35%) |
| `join` | 7 | 6 | 1 | 0 | 0 | 1 (14%) |
| `lock` | 7 | 5 | 2 | 0 | 0 | 0 (0%) |
| `manager` | 7 | 5 | 2 | 0 | 0 | 0 (0%) |
| `memory-index` | 1 | 1 | 0 | 0 | 0 | 0 (0%) |
| `merge-policy` | 30 | 10 | 2 | 0 | 18 | 4 (13%) |
| `merge-scheduler` | 20 | 2 | 1 | 0 | 17 | 0 (0%) |
| `misc` | 15 | 13 | 2 | 0 | 0 | 1 (7%) |
| `monitor` | 27 | 18 | 9 | 0 | 0 | 1 (4%) |
| `more-like-this` | 1 | 1 | 0 | 0 | 0 | 1 (100%) |
| `normalizer` | 2 | 2 | 0 | 0 | 0 | 1 (50%) |
| `payload-encoder` | 5 | 3 | 2 | 0 | 0 | 1 (20%) |
| `payload-function` | 8 | 5 | 3 | 0 | 0 | 8 (100%) |
| `query` | 110 | 91 | 19 | 0 | 0 | 49 (45%) |
| `query-cache` | 5 | 3 | 2 | 0 | 0 | 0 (0%) |
| `query-parser` | 13 | 12 | 1 | 0 | 0 | 2 (15%) |
| `replication` | 7 | 3 | 4 | 0 | 0 | 1 (14%) |
| `rescorer` | 5 | 2 | 3 | 0 | 0 | 2 (40%) |
| `sandbox` | 37 | 26 | 11 | 0 | 0 | 0 (0%) |
| `scoring` | 14 | 3 | 11 | 0 | 0 | 4 (29%) |
| `searcher` | 32 | 0 | 0 | 0 | 32 | 6 (19%) |
| `similarity` | 51 | 37 | 14 | 0 | 0 | 43 (84%) |
| `sort` | 17 | 12 | 1 | 4 | 0 | 3 (18%) |
| `spatial` | 49 | 35 | 14 | 0 | 0 | 0 (0%) |
| `spatial3d` | 54 | 27 | 27 | 0 | 0 | 0 (0%) |
| `spell` | 18 | 16 | 2 | 0 | 0 | 16 (89%) |
| `stemmer` | 32 | 31 | 1 | 0 | 0 | 29 (91%) |
| `suggester` | 27 | 23 | 4 | 0 | 0 | 21 (78%) |
| `synonym` | 8 | 8 | 0 | 0 | 0 | 0 (0%) |
| `token-attribute` | 19 | 19 | 0 | 0 | 0 | 0 (0%) |
| `token-filter` | 151 | 145 | 6 | 0 | 0 | 87 (58%) |
| `tokenizer` | 23 | 21 | 2 | 0 | 0 | 11 (48%) |
<!-- generated:ledger-families:end -->

## Hub types

A hub is a type that concentrates many behaviours in its methods. The following table
lists the hubs and their operations.

<!-- generated:ledger-hubs:begin -->
| Hub type | Public operations | With a namesake in ruscene |
|---|---:|---:|
| `index.IndexWriter` | 54 | 12 (22%) |
| `index.IndexWriterConfig` | 39 | 3 (8%) |
| `index.LiveIndexWriterConfig` | 33 | 0 (0%) |
| `index.IndexReader` | 22 | 6 (27%) |
| `index.DirectoryReader` | 8 | 0 (0%) |
| `index.LeafReader` | 25 | 0 (0%) |
| `index.CheckIndex` | 23 | 0 (0%) |
| `index.TieredMergePolicy` | 18 | 1 (6%) |
| `index.ConcurrentMergeScheduler` | 17 | 0 (0%) |
| `search.IndexSearcher` | 32 | 6 (19%) |
| `store.Directory` | 15 | 11 (73%) |
| `document.FieldType` | 35 | 11 (31%) |
| `queries.intervals.Intervals` | 29 | 11 (38%) |
<!-- generated:ledger-hubs:end -->

An operation row covers every overload of the method. An operation belongs to the work
package that delivers the capability behind it, which is not always the package of its
type. The rules are in `OPERATION_PACKAGES` of the tool.

## Components registered by name

Lucene finds the following kinds of component by name. In ruscene a registry does the
same job ([02-scope.md](02-scope.md#java-mechanisms)).

<!-- generated:ledger-names:begin -->
| Service | Components | By module |
|---|---:|---|
| `CharFilterFactory` | 8 | `analysis-common` 6, `analysis-icu` 1, `analysis-kuromoji` 1 |
| `TokenFilterFactory` | 139 | `analysis-common` 115, `analysis-icu` 3, `analysis-kuromoji` 8, `analysis-morfologik` 1, `analysis-nori` 3, `analysis-opennlp` 3, `analysis-phonetic` 4, `analysis-stempel` 1, `suggest` 1 |
| `TokenizerFactory` | 19 | `analysis-common` 13, `analysis-icu` 1, `analysis-kuromoji` 1, `analysis-nori` 1, `analysis-opennlp` 1, `analysis-smartcn` 1, `core` 1 |
| `Codec` | 16 | `backward-codecs` 14, `codecs` 1, `core` 1 |
| `DocValuesFormat` | 2 | `backward-codecs` 1, `core` 1 |
| `KnnVectorsFormat` | 15 | `backward-codecs` 9, `codecs` 1, `core` 3, `sandbox` 2 |
| `PostingsFormat` | 22 | `backward-codecs` 7, `codecs` 6, `core` 1, `sandbox` 1, `suggest` 7 |
| `SortFieldProvider` | 4 | `core` 4 |
<!-- generated:ledger-names:end -->

The table leaves out the components that tool modules register, such as the test codecs
of `test-framework`. [`data/lucene-names.tsv`](data/lucene-names.tsv) lists those too.

The codec names matter for interchange. A segment records the name of its codec and of
each per-field format, and a reader must resolve every name it finds.
[05-formats.md](05-formats.md) lists them. A sorted index records the name of a sort-field
provider in the same way.

## How rucene-search uses the ledger

rucene-search published which Lucene types its reference imports, and the level of its
engine contract at which each is first needed.
[`data/rucene-search-levels.tsv`](data/rucene-search-levels.tsv) is a copy of that list.
The ledger tool copies the level into the column `rucene_search_level` of the ledger and
of [`data/lucene-types.tsv`](data/lucene-types.tsv). The column holds one of the
following values:

| Value | Meaning |
|---|---|
| `L0` to `L4` | The contract level that first needs the type |
| `D` | Only features that rucene-search defers import the type |
| `N` | rucene-search replaces the mechanism the type serves |
| `-` | rucene-search's reference does not import the type |

A level orders work inside a package: rows with a level come before rows without one.
[06-engine-requirements.md](06-engine-requirements.md#rucene-search-levels) maps the
levels to gates.

## Files

| File | One row per | Columns |
|---|---|---|
| [`data/feature-ledger.tsv`](data/feature-ledger.tsv) | Feature | `id`, `kind`, `module`, `family`, `name`, `lucene`, `package_id`, `rucene_search_level`, `state`, `ruscene_path` |
| [`data/lucene-types.tsv`](data/lucene-types.tsv) | Top-level Lucene type | `module`, `package`, `type`, `kind`, `visibility`, `lines`, `tag`, `role`, `family`, `package_id`, `rucene_search_level`, `state`, `ruscene_path` |
| [`data/lucene-names.tsv`](data/lucene-names.tsv) | Registered component | `module`, `service`, `name`, `class` |
| [`data/lucene-modules.tsv`](data/lucene-modules.tsv) | Lucene module | `module`, `crate`, `lane`, `form`, sizes, `types`, `features` |
| [`data/ruscene-types.tsv`](data/ruscene-types.tsv) | Type name in ruscene | `name`, `path`, `lucene_modules` |
| [`data/rucene-search-levels.tsv`](data/rucene-search-levels.tsv) | Lucene type that rucene-search's reference imports. This file is an input. | `module`, `package`, `type`, `first_level` |

The column `package_id` names the work package that owns the row. The column `tag`
carries Lucene's own marker for experimental or internal APIs.

## Keeping the ledger true

1. Rerun the tool whenever the code changes. Work package E0-07 adds the CI check that
   fails when the committed data differs from a fresh run.
2. Never mark a row by hand. A row becomes `verified` only through the oracle manifest.
3. When a row is wrong, change the rules in the tool, or the overrides file once E0-07
   has added it. Never change the data.
4. When Lucene's version changes, rerun the tool on the new release and review the
   difference (P17).
