#!/bin/sh
# Diffs ruscene's SpellChecker against Lucene's own implementation.
#
# Compiles tools/spell_checker/Oracle.java against the real Lucene jars, feeds
# both it and the Rust port the same generated script of cases, and diffs the
# results each one returns. Any difference is a porting bug: the oracle is
# Lucene's Java.
#
# Usage: sh tools/spell_checker/java_oracle.sh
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

mkdir -p target/spell-checker-classes
"$JDK/bin/javac" -cp "$CP" -d target/spell-checker-classes tools/spell_checker/Oracle.java || exit 1

cargo run --quiet --offline --example spell_checker_oracle -- --generate > target/spell-checker-cases.txt || exit 1

"$JDK/bin/java" -cp "target/spell-checker-classes:$CP" Oracle < target/spell-checker-cases.txt \
  > target/spell-checker.java.out || exit 1
cargo run --quiet --offline --example spell_checker_oracle -- target/spell-checker-cases.txt \
  > target/spell-checker.rust.out || exit 1

if diff -q target/spell-checker.java.out target/spell-checker.rust.out > /dev/null; then
  printf 'identical (%s lines)\n' "$(wc -l < target/spell-checker.rust.out)"
  exit 0
fi
n=$(diff target/spell-checker.java.out target/spell-checker.rust.out | grep -c '^<')
printf 'DIFFERS on %s lines\n' "$n"
diff target/spell-checker.java.out target/spell-checker.rust.out | head -80
exit 1
