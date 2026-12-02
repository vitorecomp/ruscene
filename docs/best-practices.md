# Best practices

Status: draft 1, 2026-12-02.

This document lists the working rules for everyone who changes this repository, human or
agent. The rules exist to keep three promises of the specification: behave like Java
Lucene, exchange indices with it, and match its speed with half its memory.

A rule states what to do and why. Where a check enforces a rule, the rule names the check.
Identifiers such as D06 and P04 refer to the
[decision log](../specs/00-decisions.md). Identifiers such as E0-10 refer to the work
packages of the [plans](../specs/08-plan-engine.md).

## Conformance

1. **Observe, do not remember.** Before porting a behaviour, run it on Java Lucene 10.6.0
   and capture what it does. Recollection of how Lucene behaves is not a source, and
   neither is the behaviour of another Lucene release.
2. **Let Java write the fixtures.** A fixture is the trace of the Java side of an oracle.
   Never write a fixture by hand, and never generate one with ruscene
   ([oracle rules](../specs/07-conformance.md#rules)). A fixture written by the code under
   test proves only that the code agrees with itself.
3. **Take cases from Lucene's tests.** For a feature with an upstream test class, the
   oracle uses that class's cases and names the class in the manifest. The test is a
   source of cases. It is not ported (D06).
4. **Go beyond ASCII.** Every case list that contains text includes characters outside
   the Basic Multilingual Plane. Offsets and lengths differ between UTF-8 and UTF-16 only
   there (P06).
5. **Do not count a name as a feature.** A type that carries a Lucene name shows that work
   started. A feature is done when an oracle in the manifest covers it and the live job is
   green (P04).
6. **Prove the whole, not only the parts.** A format with passing byte tests can still sit
   in an index that Java cannot open. The baseline found exactly that. Close work with an
   end-to-end check: an index that opens on the other side, or a result list that is
   equal.
7. **Register every deviation.** Behaviour that differs on purpose gets an entry in the
   deviation register and the owner's approval. An unregistered difference is a defect.
8. **Correct, do not fork.** Code that differs from Lucene in a format or in observable
   behaviour is fixed. It is not kept as a second variant beside the correct one (P22).
9. **Read only the pinned sources.** The reference is the tag `releases/lucene/10.6.0`.
   The sources explain behaviour. They are not a structure to copy (D01).

## Index formats

1. **Never invent a format, a codec name, or a file name.** An index holds only what
   Lucene defines. At the baseline the compound file carried the codec name
   `RusceneCompound`. That name alone makes a compound index unreadable for Java.
2. **Use Lucene's file names exactly.** A per-field format writes
   `<segment>_<format>_<suffix>.<extension>` and records both values as field attributes.
   The segment-info file lists the files under those names
   ([specs/05-formats.md](../specs/05-formats.md#the-index-directory)).
3. **Write what readers require, not only what the layout shows.** Java's readers look up
   the attributes that a format records in the segment info, for example the stored-fields
   mode. A file can match the layout byte for byte and still leave out what a reader
   needs.
4. **Keep ruscene's own notes inside Lucene's structures.** Anything ruscene wants to
   remember about a segment goes into a diagnostics key. It never goes into a new file or
   a new header.
5. **Run the interchange probe after every change to a format, a file name, or the
   writer.** `specs/tools/interop-probe/run.sh` writes an index on each side and opens it
   on the other. A change that makes a passing variant fail does not merge.
6. **Tolerate only what cannot be equal.** Byte comparisons tolerate three differences:
   the diagnostics of a segment, the order of hash-ordered maps, and DEFLATE output.
   Nothing else is tolerated ([specs/05-formats.md](../specs/05-formats.md#byte-identity)).
7. **Decode defensively.** Every length, count, and offset read from a file is checked
   before it is used. A corrupt file produces the corruption error. It never produces a
   panic or an allocation of the size the file claims (R-D2).

## Feature ledger

1. **Never edit a data file or a generated region by hand.** The files under `specs/data`
   and the regions between `generated:` markers come from
   `specs/tools/lucene_ledger.py`.
2. **Regenerate after the code changes.** Rerun the tool and commit the data together
   with the change, so that the namesake counts stay true.
3. **Change the rule, not the row.** When the ledger puts a type in the wrong family or
   the wrong work package, correct the rule in the tool.
4. **Mark nothing verified by hand.** A row becomes `verified` only through the oracle
   manifest (P04).

## Rust

1. **No panic on data.** Code that handles index bytes, documents, or queries returns a
   typed error. `unwrap` and `expect` are for tests and for invariants that the type
   system cannot express, with a comment that states the invariant. Work package E0-10
   adds the lint that enforces this.
2. **Use the error kinds.** Corruption, a format that is too old or too new, a lock that
   cannot be obtained, use after close, end of input, and I/O failure are distinct kinds
   (P13). A new failure site picks one of them.
3. **Keep `unsafe` in its two modules.** Only the memory-mapping module and the SIMD
   kernels may contain `unsafe`. Each has a safe fallback, and the tests run both (P09).
4. **Add no dependency outside the allow-list.** A package may add a crate that
   [technical-references.md](technical-references.md#rust-ecosystem-candidates) names as a
   candidate for it, with its licence and its effect on build time and binary size. Any
   other dependency needs the owner's approval. No default feature links C, C++, or JVM
   code (P10).
5. **Start no thread outside the background components.** The concurrent merge scheduler
   and the reopen thread own threads, each with a bound. Everything else runs on the
   caller's threads or on an executor that the caller supplies (P14).
6. **Inject identifiers, clocks, and random seeds.** A writer that draws its own random
   identifier cannot produce the same bytes twice. Deterministic writes are how byte
   identity is tested (P05).
7. **Treat terms as bytes and offsets as UTF-16 code units** once package E0-09 has
   changed the conventions (P06, P07, O02). Until then, add no code that depends on a
   term being a string or on an offset being a byte position.
8. **Use Lucene's limits and numeric types.** Document numbers are 32-bit. The constants
   of [specs/05-formats.md](../specs/05-formats.md#limits) are defined once and used
   everywhere (P08).
9. **Use checked conversions** between numeric types wherever a file or a caller controls
   the value.
10. **Stay on stable Rust**, edition 2024 (P12).

## API

1. **Keep today's paths working.** `ruscene::store`, `index`, `search`, and the other
   module paths are a promise (D02). Code that moves to another crate is re-exported
   under its old path.
2. **Provide the behaviour, not the class.** A Lucene feature may be reached through a
   different type, a function, or a module (D01). Do not add a type only because Lucene
   has one of that name.
3. **Name the Lucene counterpart in the documentation.** A public item that covers a
   Lucene feature says which one, with the Lucene name in full, so that a reader of
   Lucene finds it.
4. **Offer the streaming form first.** A method that returns a whole collection is a
   convenience over a cursor. New code never requires the whole collection
   ([design.md](design.md#6-reading)).
5. **List what Lucene does not have.** A public item without a Lucene counterpart goes
   into the extras register with its reason (P21).
6. **Keep Lucene's defaults.** A setting that the caller does not supply takes the value
   that Lucene uses (P25).

## Memory and speed

1. **Let cost follow the request, not the index.** Opening a reader, running a top-10
   query, or loading one document must not cost time or memory in proportion to the
   number of documents.
2. **Leave index data in files.** Read through the directory on demand. The page cache
   holds the data, not the heap.
3. **Bound everything.** Every buffer and every cache has a limit that the caller sets,
   and every long-lived structure reports its size.
4. **Keep hot loops free of allocation.** Postings decoding, scoring, and collection
   reuse their buffers.
5. **Measure before and after.** A change made for speed carries numbers from the bench
   lab or a micro-benchmark.
6. **Compare with Java Lucene under the same limits.** A number without the reference's
   number beside it does not show parity ([benchmarks.md](benchmarks.md)).
7. **State how a published number was measured.** A figure in the README or in a commit
   message names the harness, the corpus, the machine limits, and the revision. A figure
   from ruscene's own harness is labelled as such.

## Testing

1. **Write the test at the lowest layer that can fail.** Unit and property tests for a
   module's own contract, oracles for behaviour, the interchange suite for files, the
   differential suite for whole results.
2. **Seed everything.** A randomized test prints its seed and reproduces from it.
3. **Fuzz every decoder.** A new reader of external bytes ships with a fuzz target
   (R-X2).
4. **Turn every failure into a regression oracle.** A failing seed, a fuzz finding, or a
   reported defect becomes a case before it is fixed.
5. **Never weaken a test, a tolerance, or a gate to make a build pass.** If the reference
   disagrees with the test, the test is wrong. If ruscene disagrees with the reference,
   ruscene is wrong.
6. **Keep `cargo test` free of Java.** Tests run from fixtures. The live job, not the
   developer's machine, needs the JDK and the jars.
7. **Test indices on disk, not only in memory.** Run every index-level test on each
   directory implementation. At the baseline every compound index failed to open from
   the file-system directory while the same test passed in memory.

## Work packages

The plans assign work in packages that one agent owns
([specs/08-plan-engine.md](../specs/08-plan-engine.md#how-to-read-this-plan)).

1. **Find your rows.** Filter `specs/data/feature-ledger.tsv` by `package_id`. Those rows
   are the scope of the package.
2. **Freeze interfaces first.** The interfaces between the packages of a milestone are
   merged before the packages start.
3. **Own your files.** Change only the files that your package owns. Where packages share
   a module, the interface freeze assigns its files. Ask the owner of another file for
   the change you need.
4. **Do not build on what is about to change.** A package that defines queries, scorers,
   or collectors waits for the frozen extension interfaces of E3-07. Building it on the
   eager engine means building it twice.
5. **Finish with evidence.** A package ends with its oracles in the manifest, the live
   job green, the ledger regenerated, and the status section of the README updated.
6. **Escalate ambiguity.** A question the specification does not answer goes to the
   decision log as an open point. Do not settle it silently in code.
7. **Report honestly.** State what was verified and what was not. A result that was not
   measured is reported as not measured.

## Documentation and commits

1. **Change the specification first.** A change of behaviour, scope, or plan starts in
   [`specs/`](../specs/README.md), with the decision log updated, and then reaches the
   code.
2. **Keep the two folders apart.** `specs/` states what must hold. `docs/` explains how.
   When they disagree, `specs/` wins.
3. **Update only the status section of the README.** The rest of the README follows the
   specification and changes with it (O13).
4. **Follow the commit style of the repository.** Subjects use the form
   `type(scope): summary`, for example `feat(codecs): ...`, `fix(index): ...`, and
   `docs: ...`. The scope is the module. Work happens on a branch and is merged into
   `main`.
5. **Say in the commit what proves the change.** Name the oracle, the interchange cell,
   or the benchmark task that covers it.
6. **Do not commit what can be fetched.** The JDK, the Lucene jars, corpora, and built
   indices stay under `target/` or outside the repository.

## Checklist before a merge

Use the following list before a change reaches `main`:

- [ ] Formatting, Clippy with warnings as errors, and `cargo test` pass.
- [ ] Every new feature has an oracle, and its fixture came from Java.
- [ ] The interchange probe shows no new failure.
- [ ] No new panic site on data, no `unsafe` outside its modules, no new dependency
      outside the allow-list.
- [ ] No new format name, codec name, or file name that Lucene does not define.
- [ ] The ledger data is regenerated.
- [ ] Every published number states how it was measured.
- [ ] The specification is updated if behaviour, scope, or plan changed.
