#!/bin/sh
# Diffs ruscene's WordBreakSpellChecker against Lucene's own implementation.
#
# Compiles tools/word_break/Oracle.java against the real Lucene jars, feeds both
# it and the Rust port the same generated script of cases, and diffs the results
# each one returns. Any difference is a porting bug: the oracle is Lucene's Java.
#
# Usage: sh tools/word_break/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
CP=target/lucene-jar/lucene-core-10.6.0.jar:target/lucene-jar/lucene-analysis-common-10.6.0.jar:target/lucene-jar/lucene-suggest-10.6.0.jar

for jar in $(printf '%s' "$CP" | tr ':' ' '); do
  if [ ! -f "$jar" ]; then
    echo "missing $jar — download the Lucene jars from Maven Central first"
    exit 1
  fi
done

mkdir -p target/word-break-classes
"$JDK/bin/javac" -cp "$CP" -d target/word-break-classes tools/word_break/Oracle.java || exit 1

cargo run --quiet --offline --example word_break_oracle -- --generate > target/word-break-cases.txt || exit 1

"$JDK/bin/java" -cp "target/word-break-classes:$CP" Oracle < target/word-break-cases.txt \
  > target/word-break.java.out || exit 1
cargo run --quiet --offline --example word_break_oracle -- target/word-break-cases.txt \
  > target/word-break.rust.out || exit 1

if diff -q target/word-break.java.out target/word-break.rust.out > /dev/null; then
  printf 'identical (%s lines)\n' "$(wc -l < target/word-break.rust.out)"
  exit 0
fi
n=$(diff target/word-break.java.out target/word-break.rust.out | grep -c '^<')
printf 'DIFFERS on %s lines\n' "$n"
diff target/word-break.java.out target/word-break.rust.out | head -80
exit 1
