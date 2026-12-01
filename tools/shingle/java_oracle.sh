#!/bin/sh
# Diffs ruscene's ShingleFilter against Lucene's own implementation.
#
# Compiles tools/shingle/Oracle.java against the real Lucene jars, feeds both it
# and the Rust port the same generated script of cases, and diffs the results
# each one returns. Any difference is a porting bug: the oracle is Lucene's Java.
#
# Usage: sh tools/shingle/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
CP=target/lucene-jar/lucene-core-10.6.0.jar:target/lucene-jar/lucene-analysis-common-10.6.0.jar

for jar in $(printf '%s' "$CP" | tr ':' ' '); do
  if [ ! -f "$jar" ]; then
    echo "missing $jar — download the Lucene jars from Maven Central first"
    exit 1
  fi
done

mkdir -p target/shingle-classes
"$JDK/bin/javac" -cp "$CP" -d target/shingle-classes tools/shingle/Oracle.java || exit 1

cargo run --quiet --offline --example shingle_oracle -- --generate > target/shingle-cases.txt || exit 1

"$JDK/bin/java" -cp "target/shingle-classes:$CP" Oracle < target/shingle-cases.txt \
  > target/shingle.java.out || exit 1
cargo run --quiet --offline --example shingle_oracle -- target/shingle-cases.txt \
  > target/shingle.rust.out || exit 1

if diff -q target/shingle.java.out target/shingle.rust.out > /dev/null; then
  printf 'identical (%s lines)\n' "$(wc -l < target/shingle.rust.out)"
  exit 0
fi
n=$(diff target/shingle.java.out target/shingle.rust.out | grep -c '^<')
printf 'DIFFERS on %s lines\n' "$n"
diff target/shingle.java.out target/shingle.rust.out | head -60
exit 1
