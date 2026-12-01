#!/bin/sh
# Diffs ruscene's AnalyzingInfixSuggester against Lucene's own implementation.
#
# Compiles tools/infix/Oracle.java against the real Lucene jars, feeds both it
# and the Rust port the same generated script of cases, and diffs the results
# each one returns. Any difference is a porting bug: the oracle is Lucene's Java.
#
# Usage: sh tools/infix/java_oracle.sh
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

mkdir -p target/infix-classes
"$JDK/bin/javac" -cp "$CP" -d target/infix-classes tools/infix/Oracle.java || exit 1

cargo run --quiet --offline --example infix_oracle -- --generate > target/infix-cases.txt || exit 1

"$JDK/bin/java" -cp "target/infix-classes:$CP" Oracle < target/infix-cases.txt \
  > target/infix.java.out || exit 1
cargo run --quiet --offline --example infix_oracle -- target/infix-cases.txt \
  > target/infix.rust.out || exit 1

if diff -q target/infix.java.out target/infix.rust.out > /dev/null; then
  printf 'identical (%s lines)\n' "$(wc -l < target/infix.rust.out)"
  exit 0
fi
n=$(diff target/infix.java.out target/infix.rust.out | grep -c '^<')
printf 'DIFFERS on %s lines\n' "$n"
diff target/infix.java.out target/infix.rust.out | head -40
exit 1
