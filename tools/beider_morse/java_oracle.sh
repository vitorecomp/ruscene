#!/bin/sh
# Diffs ruscene's Beider-Morse port against Apache Commons Codec's.
#
# Compiles tools/beider_morse/Oracle.java against the real Commons Codec jar,
# feeds both it and the Rust port the same generated script of cases, and diffs
# the results each one returns. Any difference is a porting bug: the oracle is
# the same engine Lucene's BeiderMorseFilter calls.
#
# Usage: sh tools/beider_morse/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
CP=target/lucene-jar/commons-codec-1.17.1.jar

if [ ! -f "$CP" ]; then
  echo "missing $CP — download commons-codec from Maven Central first"
  exit 1
fi

mkdir -p target/beider-morse-classes
"$JDK/bin/javac" -cp "$CP" -d target/beider-morse-classes tools/beider_morse/Oracle.java || exit 1

cargo run --quiet --offline --example beider_morse_oracle -- --generate > target/beider-morse-cases.txt || exit 1

"$JDK/bin/java" -cp "target/beider-morse-classes:$CP" Oracle < target/beider-morse-cases.txt \
  > target/beider-morse.java.out || exit 1
cargo run --quiet --offline --example beider_morse_oracle -- target/beider-morse-cases.txt \
  > target/beider-morse.rust.out || exit 1

if diff -q target/beider-morse.java.out target/beider-morse.rust.out > /dev/null; then
  printf 'identical (%s lines)\n' "$(wc -l < target/beider-morse.rust.out)"
  exit 0
fi
n=$(diff target/beider-morse.java.out target/beider-morse.rust.out | grep -c '^<')
printf 'DIFFERS on %s lines\n' "$n"
diff target/beider-morse.java.out target/beider-morse.rust.out | head -80
exit 1
