#!/bin/sh
# Diffs ruscene's phonetic encoders against Apache Commons Codec's.
#
# Compiles tools/phonetic/Oracle.java against the real Commons Codec jar, feeds
# both it and the Rust port the same generated script of cases, and diffs the
# results each one returns. Any difference is a porting bug: the oracle is the
# same encoder Lucene's PhoneticFilter calls.
#
# Usage: sh tools/phonetic/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
CP=target/lucene-jar/commons-codec-1.17.1.jar

if [ ! -f "$CP" ]; then
  echo "missing $CP — download commons-codec from Maven Central first"
  exit 1
fi

mkdir -p target/phonetic-classes
"$JDK/bin/javac" -cp "$CP" -d target/phonetic-classes tools/phonetic/Oracle.java || exit 1

cargo run --quiet --offline --example phonetic_oracle -- --generate > target/phonetic-cases.txt || exit 1

"$JDK/bin/java" -cp "target/phonetic-classes:$CP" Oracle < target/phonetic-cases.txt \
  > target/phonetic.java.out || exit 1
cargo run --quiet --offline --example phonetic_oracle -- target/phonetic-cases.txt \
  > target/phonetic.rust.out || exit 1

if diff -q target/phonetic.java.out target/phonetic.rust.out > /dev/null; then
  printf 'identical (%s lines)\n' "$(wc -l < target/phonetic.rust.out)"
  exit 0
fi
n=$(diff target/phonetic.java.out target/phonetic.rust.out | grep -c '^<')
printf 'DIFFERS on %s lines\n' "$n"
diff target/phonetic.java.out target/phonetic.rust.out | head -80
exit 1
