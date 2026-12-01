#!/bin/sh
# Diffs ruscene's TokenStreamToAutomaton against Lucene's own implementation.
#
# Compiles tools/ts2a/Oracle.java — a TokenStream replaying a script of tokens —
# against the real Lucene jar, feeds both it and the Rust port the same
# generated script of cases, and diffs the strings each resulting automaton
# accepts. Any difference is a porting bug: the oracle is Lucene's Java.
#
# Usage: sh tools/ts2a/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
JAR=target/lucene-jar/lucene-core-10.6.0.jar

if [ ! -f "$JAR" ]; then
  echo "missing $JAR — download lucene-core from Maven Central first"
  exit 1
fi

mkdir -p target/ts2a-classes
"$JDK/bin/javac" -cp "$JAR" -d target/ts2a-classes tools/ts2a/Oracle.java || exit 1

cargo run --quiet --offline --example ts2a_oracle -- --generate > target/ts2a-cases.txt || exit 1

"$JDK/bin/java" -cp "target/ts2a-classes:$JAR" Oracle < target/ts2a-cases.txt \
  > target/ts2a.java.out || exit 1
cargo run --quiet --offline --example ts2a_oracle -- target/ts2a-cases.txt \
  > target/ts2a.rust.out || exit 1

if diff -q target/ts2a.java.out target/ts2a.rust.out > /dev/null; then
  printf 'identical (%s cases)\n' "$(grep -c '^[01]\t[01]\t[01]\t' target/ts2a-cases.txt)"
  exit 0
fi

n=$(diff target/ts2a.java.out target/ts2a.rust.out | grep -c '^<')
printf 'DIFFERS on %s cases\n' "$n"
diff target/ts2a.java.out target/ts2a.rust.out | head -20
exit 1
