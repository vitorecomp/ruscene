# Instructions for coding agents

ruscene is a Rust port of Apache Lucene 10.6.0. A specification states what the port must
do, how completion is judged, and in which order the work happens. Read it before you
change code. Where this file and the specification disagree, the specification wins.

## Read first

1. [specs/README.md](specs/README.md): the reading order and the vocabulary.
2. [specs/00-decisions.md](specs/00-decisions.md): what the owner decided (D), what was
   inherited (I), what was only proposed (P), and what is still open (O).
3. [specs/03-baseline.md](specs/03-baseline.md): what the code does today, as measured.
4. [docs/best-practices.md](docs/best-practices.md): the working rules, with a checklist.

## What "done" means

- **A feature is a row** of `specs/data/feature-ledger.tsv`. The port is complete when
  every row is verified or has a registered deviation, every gate passes, and
  rucene-search's engine contract passes
  ([specs/01-product-spec.md](specs/01-product-spec.md#definition-of-complete)).
- **A feature is verified by an oracle**: Java Lucene 10.6.0 and ruscene print the same
  trace for the same cases, the fixture comes from the Java side, and the oracle manifest
  links the oracle to the row.
- **A name is not a feature.** A type that carries a Lucene name, with unit tests of its
  own, counts for nothing until an oracle covers it.
- **Indices must move between ruscene and Java Lucene.** Java's `CheckIndex` must pass on
  what ruscene writes, and ruscene must open what Java writes. Neither holds today.

## How to pick work

1. Open the plan: [specs/08-plan-engine.md](specs/08-plan-engine.md) for the engine,
   [specs/09-plan-breadth.md](specs/09-plan-breadth.md) for every other module.
2. Take a work package whose "Needs" column is satisfied. Its "Proves" column says what
   closes it.
3. List the features of the package: filter `specs/data/feature-ledger.tsv` by the column
   `package_id`.
4. Follow the definition of done in the plan.

Three things to know before you choose:

- **Some open points block packages.** The column "Blocks" of the decision log says
  which. O01 and O02 block the first milestone, and O08 blocks its bench lab. Do not
  start a blocked package on the proposed answer.
- **Known defects are free to fix now.** The baseline documents them: the slices of
  `FsDirectory`, the per-field file names, the compound format, the missing doc-values
  skip index, and the empty segment attributes
  ([specs/05-formats.md](specs/05-formats.md#baseline-and-first-steps)).
- **Do not build on the eager engine.** A package that defines queries, scorers, or
  collectors waits for the frozen extension interfaces of package E3-07.

## Hard rules

- Write no format, codec name, or file name that Lucene does not define.
- Write no fixture by hand, and generate none with ruscene.
- Write `unsafe` only in the two modules that the specification designates (P09). Add a
  dependency only if the specification names it as a candidate for your package, in
  [docs/technical-references.md](docs/technical-references.md#rust-ecosystem-candidates).
  Anything else needs the owner's approval. Package E0-10 turns both rules into
  allow-lists.
- Return typed errors. Data must never cause a panic.
- Start a thread only inside the two background components that the specification names
  (P14).
- Do not edit `specs/data/` or a generated region of a document by hand. Rerun the ledger
  tool.
- Do not change a decision (D). Record a question the specification does not answer as an
  open point in the decision log, and leave it for the owner.
- In `README.md`, update only the section "Status". The rest follows the specification.
- Report what you verified and what you did not. A number in the README or in a commit
  message states how it was measured.

## Commands

```console
$ cargo fmt --all --check
$ cargo clippy --all-targets --all-features -- -D warnings
$ cargo test --all-features
$ specs/tools/interop-probe/run.sh
```

The probe needs a JDK of version 21 or newer. It downloads the Lucene jar on its first
run. At revision `19d6366` it reports 7 failures in 12 checks.

After a change to the code, regenerate the ledger data and the tables of the documents:

```console
$ git clone --depth 1 --branch releases/lucene/10.6.0 \
      https://github.com/apache/lucene target/lucene-src
$ python3 specs/tools/lucene_ledger.py --lucene target/lucene-src \
      --update-doc specs/README.md --update-doc specs/02-scope.md \
      --update-doc specs/03-baseline.md --update-doc specs/04-feature-ledger.md \
      --update-doc specs/08-plan-engine.md --update-doc specs/09-plan-breadth.md
```
