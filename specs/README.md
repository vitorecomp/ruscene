# ruscene specifications

Status: draft 1, 2026-12-02. The baseline was measured at revision `19d6366`.

This folder is the normative specification of ruscene. It states what a complete port of
Apache Lucene must do, how completion is judged, and in which order the work happens. The
[`docs/`](../docs) folder explains how the system is built. When the two disagree, this
folder wins.

## Reading order

Read the documents in the following order:

| # | Document | Question it answers |
|---|---|---|
| 0 | [00-decisions.md](00-decisions.md) | What was decided, what was inherited, what was only proposed, and what is still open? |
| 1 | [01-product-spec.md](01-product-spec.md) | What is the product, what does "complete" mean, and when is a release done? |
| 2 | [02-scope.md](02-scope.md) | Which Lucene modules are ported, and in which form? |
| 3 | [03-baseline.md](03-baseline.md) | What does the code do today, as measured? |
| 4 | [04-feature-ledger.md](04-feature-ledger.md) | Which features does Lucene have, and how is each one counted? |
| 5 | [05-formats.md](05-formats.md) | Which files make up an index, and what does interchange with Java Lucene require? |
| 6 | [06-engine-requirements.md](06-engine-requirements.md) | What must the engine be able to do, and how does that map to rucene-search's contract? |
| 7 | [07-conformance.md](07-conformance.md) | How are behaviour, interchange, scale, speed, and safety verified? |
| 8 | [08-plan-engine.md](08-plan-engine.md) | Which milestones and work packages complete the engine? |
| 9 | [09-plan-breadth.md](09-plan-breadth.md) | Which work packages complete the other modules? |

## Pinned references

Every statement about Lucene refers to the following releases (I01). A version bump is a
specification change.

| Component | Release | Source |
|---|---|---|
| Apache Lucene | 10.6.0 (2026-10-29) | Source: `apache/lucene`, tag `releases/lucene/10.6.0`. Binaries: `org.apache.lucene:lucene-*:10.6.0` on Maven Central. |
| Default codec of that release | `Lucene104` | `org.apache.lucene.codecs.lucene104.Lucene104Codec` |
| rucene-search engine contract | Draft 1 (2026-12-01) | `vitorecomp/rucene-search`, `specs/05-engine-contract.md` |
| ICU4J, as used by Lucene | 77.1 | Lucene's `gradle/libs.versions.toml` |
| Apache OpenNLP, as used by Lucene | 2.5.10 | Same file |
| Morfologik, as used by Lucene | 2.1.9 | Same file |
| Spatial4j and S2, as used by Lucene | 0.8 and 1.0.0 | Same file |
| Apache Commons Codec, as used by Lucene | 1.17.2 | Same file |

Lucene is licensed under Apache-2.0. Its `NOTICE.txt` states the licence of each library
and data set it ships. [02-scope.md](02-scope.md#third-party-libraries) lists them.

## Data and tools

The tables in the specification are generated from the pinned sources and from this
repository. The data files and the tools that produce them are part of the specification:

| Path | Content |
|---|---|
| [`data/lucene-modules.tsv`](data/lucene-modules.tsv) | One row per Lucene source module: crate, lane, form, and sizes |
| [`data/lucene-types.tsv`](data/lucene-types.tsv) | One row per top-level Lucene type: role, family, work package, and namesake in ruscene |
| [`data/feature-ledger.tsv`](data/feature-ledger.tsv) | One row per feature. This file defines "complete". |
| [`data/lucene-names.tsv`](data/lucene-names.tsv) | One row per component that Lucene registers by name |
| [`data/ruscene-types.tsv`](data/ruscene-types.tsv) | One row per type name found in ruscene, with the Lucene modules that have a type of that name |
| [`data/rucene-search-levels.tsv`](data/rucene-search-levels.tsv) | An input: for each Lucene type that rucene-search's reference imports, the contract level that first needs it. Copied from rucene-search, draft 1. |
| [`tools/lucene_ledger.py`](tools/lucene_ledger.py) | Produces the first five files and rewrites the generated regions of the documents |
| [`tools/interop-probe/`](tools/interop-probe) | Writes an index with each implementation and opens it with the other. It produced the interchange findings of the baseline. |

The ledger tool needs Python 3 and a source checkout of the pinned Lucene release. The
probe needs Cargo, a JDK of version 21 or newer, and, on its first run, network access to
Maven Central. Each tool documents its command line in its header.

Rerun the ledger tool after the code changes. The following line states what the last run
scanned.

<!-- generated:revision:begin -->
The generated tables and the data files describe ruscene at revision `19d6366` and
Lucene 10.6.0.
<!-- generated:revision:end -->

## Vocabulary

The specification uses the following terms with one meaning each:

- **Reference**: Java Lucene at the pinned release.
- **Feature**: a row of the feature ledger. A feature is a unit of Lucene behaviour that a
  user can observe.
- **Namesake**: a ruscene type or module that carries the name of a Lucene type. A
  namesake shows that someone started. It is not evidence of behaviour.
- **Oracle**: a Java program that runs the reference and a Rust program that runs ruscene
  on the same cases. Both print a trace, and the traces must be equal.
- **Fixture**: an oracle trace that is checked in, so that tests run without Java.
- **Interchange**: an index written by one implementation opens, checks clean, and returns
  the same results on the other.
- **Gate**: a set of automated checks that must all pass before a milestone closes.
- **Lane**: a sequence of work packages that can proceed independently of other lanes.
- **Hub type**: a Lucene type such as `IndexWriter` whose public methods are features of
  their own.
- **Deviation**: a place where ruscene behaves differently from the reference on purpose.
  Every deviation is recorded in the deviation register described in
  [07-conformance.md](07-conformance.md#deviation-register).
- **Coding agent**: the agent that writes the port. On 2026-12-02 every commit after the
  2023 skeleton came from one such agent.
- **Requirement keywords**: "must" marks a requirement that a gate checks. "Should" marks a
  goal that is measured but does not block a release.

## Changing a specification

1. Change the decision log first. A new decision gets the next free identifier. A changed
   one keeps its identifier and records the previous value.
2. Change the documents that cite the decision.
3. If the pinned Lucene release changes, or the ledger rules change, rerun the ledger tool
   and commit the regenerated data together with the documents.
4. Never edit a generated region or a data file by hand.
