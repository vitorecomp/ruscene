#!/bin/sh
# Diffs ruscene's FreeTextSuggester against Lucene's own implementation.
#
# Compiles tools/free_text/Oracle.java against the real Lucene jars, feeds both
# it and the Rust port the same generated script of cases, and diffs the results
# each one returns. Any difference is a porting bug: the oracle is Lucene's Java.
#
# Usage: sh tools/free_text/java_oracle.sh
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

mkdir -p target/free-text-classes
"$JDK/bin/javac" -cp "$CP" -d target/free-text-classes tools/free_text/Oracle.java || exit 1

cargo run --quiet --offline --example free_text_oracle -- --generate > target/free-text-cases.txt || exit 1

"$JDK/bin/java" -cp "target/free-text-classes:$CP" Oracle < target/free-text-cases.txt \
  > target/free-text.java.out || exit 1
cargo run --quiet --offline --example free_text_oracle -- target/free-text-cases.txt \
  > target/free-text.rust.out || exit 1

if diff -q target/free-text.java.out target/free-text.rust.out > /dev/null; then
  printf 'identical (%s lines)\n' "$(wc -l < target/free-text.rust.out)"
  exit 0
fi
n=$(diff target/free-text.java.out target/free-text.rust.out | grep -c '^<')
printf 'DIFFERS on %s lines\n' "$n"
diff target/free-text.java.out target/free-text.rust.out | head -80
exit 1
