# Index formats and interchange

Status: draft 1, 2026-12-02.

This document states which files make up an index, how they are named and framed, and what
exchanging an index with Java Lucene requires. It implements D06 and P05.

The file inventory below was read from an index that Java Lucene 10.6.0 wrote on
2026-12-02 with its default codec. The program that wrote it is
`specs/tools/interop-probe/FullIndex.java`.

## The index directory

An index is a flat directory of files:

| Kind | Name | Example |
|---|---|---|
| Commit point | `segments_<generation>` | `segments_2` |
| Write lock | `write.lock` | `write.lock` |
| Segment file | `<segment>.<extension>` | `_0.fdt` |
| Per-field format file | `<segment>_<format>_<suffix>.<extension>` | `_0_Lucene104_0.doc` |
| Generational file | `<segment>_<generation>.<extension>` | `_0_1.liv` |
| Compound file and its entry table | `<segment>.cfs`, `<segment>.cfe` | `_0.cfs` |

The naming rules are:

- A segment name is an underscore followed by a counter in base 36.
- Generations are written in base 36.
- A per-field format carries the name of the format and a numeric suffix. The same two
  values are stored as attributes of each field in the field-infos file, under
  `PerFieldPostingsFormat.format` and `PerFieldPostingsFormat.suffix`, and likewise for
  doc values and vectors.
- The segment-info file lists every file of the segment by name.

A reader finds files through these rules, so a wrong name makes an index unreadable. The
baseline found exactly that ([03-baseline.md](03-baseline.md#interchange-with-java-lucene)).

## Framing

Every index file is framed the same way:

| Part | Content |
|---|---|
| Header | The magic number `0x3fd76c17`, the codec name of the file as a string, and a format version. The length is 9 bytes plus the length of the name. |
| Index header | A header followed by the 16-byte identifier of the segment or commit, and a suffix string |
| Footer | The magic number `~0x3fd76c17`, an algorithm identifier, and a CRC-32 checksum of everything before it. The length is 16 bytes. |

Headers and footers are big-endian. Other data is little-endian.

## Files of the default codec

The default codec of Lucene 10.6.0 is `Lucene104`. A segment that uses every kind of
field has the following files. The header names and versions are those found in the
Java-written index.

| File | Header name | Version | Written by | Content |
|---|---|---:|---|---|
| `segments_N` | `segments` | 11 | Commit | The list of segments, their codecs, deletion and update generations, and user data |
| `.si` | `Lucene90SegmentInfo` | 0 | `Lucene99SegmentInfoFormat` | Version, document count, diagnostics, attributes, file list, index sort |
| `.fnm` | `Lucene94FieldInfos` | 2 | `Lucene94FieldInfosFormat` | Per field: number, name, index options, doc-values type, point and vector shape, attributes |
| `.fdt` | `Lucene90StoredFieldsFastData` | 1 | `Lucene90StoredFieldsFormat` | Stored fields in compressed chunks |
| `.fdx` | `Lucene90FieldsIndexIdx` | 0 | Same | Chunk index |
| `.fdm` | `Lucene90FieldsIndexMeta` | 1 | Same | Metadata of the chunk index |
| `.tvd` | `Lucene90TermVectorsData` | 0 | `Lucene90TermVectorsFormat` | Term vectors in compressed chunks |
| `.tvx` | `Lucene90TermVectorsIndexIdx` | 0 | Same | Chunk index |
| `.tvm` | `Lucene90TermVectorsIndexMeta` | 0 | Same | Metadata of the chunk index |
| `.nvd` | `Lucene90NormsData` | 0 | `Lucene90NormsFormat` | Norm values |
| `.nvm` | `Lucene90NormsMetadata` | 0 | Same | Per-field norm metadata |
| `.kdd` | `Lucene90PointsFormatData` | 1 | `Lucene90PointsFormat` | Leaf blocks of the point trees |
| `.kdi` | `Lucene90PointsFormatIndex` | 1 | Same | Inner nodes of the point trees |
| `.kdm` | `Lucene90PointsFormatMeta` | 1 | Same | Per-field tree metadata |
| `_Lucene104_0.doc` | `Lucene104PostingsWriterDoc` | 0 | `Lucene104PostingsFormat` | Document numbers, frequencies, skip data, impacts |
| `_Lucene104_0.pos` | `Lucene104PostingsWriterPos` | 0 | Same | Positions |
| `_Lucene104_0.pay` | `Lucene104PostingsWriterPay` | 0 | Same | Payloads and offsets |
| `_Lucene104_0.psm` | `Lucene104PostingsWriterMeta` | 0 | Same | Postings metadata |
| `_Lucene104_0.tim` | `BlockTreeTermsDict` | 0 | The Lucene 10.3 block tree | Term blocks |
| `_Lucene104_0.tip` | `BlockTreeTermsIndex` | 0 | Same | Term index |
| `_Lucene104_0.tmd` | `BlockTreeTermsMeta` | 0 | Same | Per-field term metadata |
| `_Lucene90_0.dvd` | `Lucene90DocValuesData` | 3 | `Lucene90DocValuesFormat` | Doc values of all five types |
| `_Lucene90_0.dvm` | `Lucene90DocValuesMetadata` | 3 | Same | Per-field doc-values metadata |
| `_Lucene90_0.dvp` | `Lucene90DocValuesDISI` | 3 | Same | Which documents have a value |
| `_Lucene90_0.dvs` | `Lucene90DocValuesSkipIndex` | 3 | Same | Skip index over doc values |
| `_Lucene99HnswVectorsFormat_0.vec` | `Lucene99FlatVectorsFormatData` | 0 | `Lucene99HnswVectorsFormat` | Raw vectors |
| `_Lucene99HnswVectorsFormat_0.vemf` | `Lucene99FlatVectorsFormatMeta` | 0 | Same | Metadata of the raw vectors |
| `_Lucene99HnswVectorsFormat_0.vex` | `Lucene99HnswVectorsFormatIndex` | 1 | Same | The HNSW graph |
| `_Lucene99HnswVectorsFormat_0.vem` | `Lucene99HnswVectorsFormatMeta` | 1 | Same | Metadata of the graph |
| `_N.liv` | `Lucene90LiveDocs` | 0 | `Lucene90LiveDocsFormat` | The live-document bitmap of generation N |
| `.cfs` | `Lucene90CompoundData` | 0 | `Lucene90CompoundFormat` | The files of the segment, concatenated |
| `.cfe` | `Lucene90CompoundEntries` | 0 | Same | Name, offset, and length of each file in the `.cfs` |

A segment-info file also carries data that readers depend on:

- **Diagnostics.** Java writes eight keys: `source`, `lucene.version`, `os`, `os.arch`,
  `os.version`, `java.runtime.version`, `java.vendor`, and `timestamp`.
- **Attributes.** The stored-fields format records its compression mode under
  `Lucene90StoredFieldsFormat.mode`.

At the baseline, ruscene writes both maps empty. According to its source, Java's
stored-fields reader refuses a segment that lacks the mode attribute
(`Lucene90StoredFieldsFormat.fieldsReader`).

## Other formats in scope

| Group | Where in Lucene | Names | Requirement |
|---|---|---|---|
| Codecs of earlier releases | `backward-codecs` | 14 codec names, 7 postings formats, 1 doc-values format, 9 vector formats | Read (R-I5) |
| Quantized vector formats of the current release | `core` | `Lucene104ScalarQuantizedVectorsFormat`, and `Lucene104HnswBinaryQuantizedVectorsFormat`, which is the name that the class `Lucene104HnswScalarQuantizedVectorsFormat` registers | Read and write |
| Alternative codecs | `codecs` | `SimpleText`, and 6 postings formats: block-tree with ordinals, bloom filtering, direct, FST, uniform split, shared-terms uniform split; one bit-vector format | Read and write |
| Completion postings | `suggest` | 7 completion postings formats | Read all, write the current one |
| Experimental formats | `sandbox` | 1 postings format and 2 vector formats | Read and write |

[`data/lucene-names.tsv`](data/lucene-names.tsv) lists every name with the class behind
it.

Lucene 10.6.0 opens an index only if a release of major version 9 or 10 created it. The
`backward-codecs` module holds the formats those releases wrote.

## Interchange requirements

The requirements R-I1 to R-I4 of [01-product-spec.md](01-product-spec.md#requirements)
apply to the following matrix. Work package E0-04 builds the harness for it. R-I5 covers
the formats of earlier releases, which the previous section lists.

| Dimension | Values |
|---|---|
| Field kinds | Tokenized text; keyword; stored values of every type; all five doc-values types; points in one and several dimensions; term vectors; float and byte vectors |
| Index options | Documents only; frequencies; positions; offsets; payloads; norms omitted |
| Files | One file per format; compound |
| Deletes and updates | None; deleted documents; doc-values updates |
| Segments | One; several; merged |
| Index sort | None; sorted |
| Stored-fields mode | Best speed; best compression |
| Text | ASCII; text outside the Basic Multilingual Plane |

Some values need a capability of a later milestone, so the cells pass in stages. A cell
belongs to the latest stage among its values:

| Stage | Values that first pass at this gate |
|---|---|
| GE1 | Every value that the next two rows do not name |
| GE4 | Doc-values updates; a sorted index |
| GE6 | Float and byte vectors |

For every cell that applies:

1. **ruscene writes, Java checks.** `CheckIndex` with assertions enabled reports no
   problem. A Java searcher returns the expected documents.
2. **Java writes, ruscene reads.** ruscene opens the index, its own index checker reports
   no problem, and the results equal Java's.
3. **Both write in turns.** Java adds documents and merges into an index that ruscene
   created, and the reverse. Both checks still pass.

## Byte identity

For a deterministic write, ruscene's files must equal Java's byte for byte (R-I3). The
format suite compares at two levels:

- **Format level.** The test drives one format writer on each side with the same input,
  including the segment identifier, the diagnostics, and the attributes. Every byte of
  the file must be equal. The oracle `tools/index/SegmentInfoOracle.java` already works
  this way.
- **Index level.** One thread adds the same documents in the same order through the index
  writer of each side. The merge policy performs no merge, or the test forces one fixed
  merge. The harness reads the segment and commit identifiers that Java drew and hands
  them to ruscene, whose writer takes identifiers from its configuration. Every file
  except the segment-info file must then be equal byte for byte.

At the index level the segment-info file is compared field by field, because its
diagnostics differ by design: Java records its runtime and the time, and ruscene records
its build (DEV-1).

Two more differences are tolerated at both levels:

- **Hash order.** A map or a set that Java writes in hash order is compared as a set.
- **DEFLATE.** Two correct DEFLATE encoders can produce different bytes for the same
  input, and the chunk index depends on the compressed sizes. The stored-fields files of
  the best-compression mode are therefore compared by the documents they decode to, and a
  compound file that contains them is compared entry by entry.

Nothing else is tolerated. Byte identity is a test method. The requirement on users'
indices is interchange.

## What ruscene writes about itself

ruscene stamps its segments as Lucene 10.6.0, so that Java accepts them. The baseline
confirms that it already does. Two further rules are proposed:

- ruscene writes the same eight diagnostics keys. For the two keys that describe the Java
  runtime, it writes values that identify the ruscene build.
- ruscene records its own version under an additional diagnostics key.

Both are deviations that the register lists as DEV-1.

## Limits

The following limits are part of the contract (P08):

| Limit | Value in Lucene 10.6.0 |
|---|---|
| Documents in an index | 2,147,483,519 (`Integer.MAX_VALUE - 128`) |
| Position of a token | 2,147,483,519 |
| Length of a term | 32,766 bytes |
| Bytes per point dimension | 16 |
| Point dimensions, and indexed dimensions | 16 and 8 |
| Default maximum vector dimension | 1,024 |

## Baseline and first steps

At revision `19d6366` no index moves between ruscene and Java Lucene
([03-baseline.md](03-baseline.md#interchange-with-java-lucene)). The known blockers are:

1. Per-field files are written without the format name and suffix, and the segment-info
   file lists them under those names.
2. The compound files use ruscene's own codec name. ruscene also fails to read a
   compound file back from its file-system directory, which is a defect of the storage
   layer and not of the format.
3. The doc-values skip index file is not written.
4. The segment-info file has empty diagnostics and empty codec attributes. Java needs the
   stored-fields mode attribute to open the segment.

The probe reports the first two. The last two come from comparing the files of both
sides and from reading Java's readers: the doc-values reader opens the skip index of
every segment that has doc values, and the stored-fields reader requires the mode
attribute. The probe has not reached them.

Blockers behind these four are not known yet. Work packages E1-02 to E1-05 in
[08-plan-engine.md](08-plan-engine.md#e1-interchangeable-index) remove them, and the probe
shows the next one each time it is rerun.
