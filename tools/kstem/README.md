# KStem port tooling

These scripts keep the Rust port of Lucene's `KStemmer` honest against Lucene's
Java, and keep the ~5 000-word dictionary out of the Rust source.

* `gen_data.sh` — pulls the string literals out of Lucene's `KStemData1..8.java`
  and the arrays inline in `KStemmer.java`, and writes
  `src/analysis/en_kstem/data.rs`. Re-run it after updating the sources.

* `java_oracle.sh` — compiles Lucene's own `KStemmer` (with a minimal
  `CharArrayMap` stub and Lucene's `OpenStringBuilder`) on a local JVM, runs it
  over a corpus (the dictionary head words plus `/usr/share/dict/cracklib-small`),
  runs the Rust port over the same words via `examples/kstem_stem.rs`, and diffs
  the two. A difference is a porting bug.

* `build_fixtures.sh` — stride-samples that corpus and the Java stems into
  `tests/data/kstem/{voc,output}.txt`, the checked-in regression fixture that
  `tests/kstem.rs` runs without a JVM.

Run order:

```sh
# fetch the Java sources into target/lucene (see the script for the URLs)
sh tools/kstem/gen_data.sh
sh tools/kstem/java_oracle.sh      # verifies against Lucene; writes target/kstem/
sh tools/kstem/build_fixtures.sh   # refreshes tests/data/kstem/
```

The JDK used by the oracle is the one the Snowball tooling uses,
`target/jdk-21.0.13.1+2/` (see `tools/snowball/README.md`).
