#!/bin/sh
# Diffs ruscene's AnalyzingSuggester against Lucene's own implementation.
#
# Compiles tools/analyzing/Oracle.java against the real Lucene jars, feeds both
# it and the Rust port the same generated script of cases, and diffs the
# suggestions each one returns. Any difference is a porting bug: the oracle is
# Lucene's Java.
#
# Usage: sh tools/analyzing/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
CP=target/lucene-jar/lucene-core-10.6.0.jar:target/lucene-jar/lucene-suggest-10.6.0.jar:target/lucene-jar/lucene-analysis-common-10.6.0.jar

for jar in $(printf '%s' "$CP" | tr ':' ' '); do
  if [ ! -f "$jar" ]; then
    echo "missing $jar — download the Lucene jars from Maven Central first"
    exit 1
  fi
done

mkdir -p target/analyzing-classes
"$JDK/bin/javac" -cp "$CP" -d target/analyzing-classes tools/analyzing/Oracle.java || exit 1

cargo run --quiet --offline --example analyzing_oracle -- --generate > target/analyzing-cases.txt || exit 1

"$JDK/bin/java" -cp "target/analyzing-classes:$CP" Oracle < target/analyzing-cases.txt \
  > target/analyzing.java.out || exit 1
cargo run --quiet --offline --example analyzing_oracle -- target/analyzing-cases.txt \
  > target/analyzing.rust.out || exit 1

if diff -q target/analyzing.java.out target/analyzing.rust.out > /dev/null; then
  printf 'identical (%s cases)\n' "$(wc -l < target/analyzing.rust.out)"
else
  n=$(diff target/analyzing.java.out target/analyzing.rust.out | grep -c '^<')
  printf 'DIFFERS on %s cases\n' "$n"
  diff target/analyzing.java.out target/analyzing.rust.out | head -20
fi

# The internals: the analyzer's view of every entry and query.
"$JDK/bin/java" -cp "target/analyzing-classes:$CP" Oracle --dump < target/analyzing-cases.txt \
  > target/analyzing.java.dump || exit 1
cargo run --quiet --offline --example analyzing_oracle -- --dump target/analyzing-cases.txt \
  > target/analyzing.rust.dump || exit 1
if diff -q target/analyzing.java.dump target/analyzing.rust.dump > /dev/null; then
  printf 'internals identical\n'
  exit 0
fi
n=$(diff target/analyzing.java.dump target/analyzing.rust.dump | grep -c '^<')
printf 'internals DIFFER on %s lines\n' "$n"
diff target/analyzing.java.dump target/analyzing.rust.dump | head -40
exit 1
