#!/bin/sh
# Diffs ruscene's geo port against Lucene's own implementation.
#
# Compiles tools/geo/Oracle.java against the real lucene-core jar, feeds both
# it and the Rust port the same generated script of cases, and diffs the results
# each one returns. Any difference is a porting bug — floats are compared as
# their raw bits.
#
# Usage: sh tools/geo/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
CP=target/lucene-jar/lucene-core-10.6.0.jar

if [ ! -f "$CP" ]; then
  echo "missing $CP — download lucene-core from Maven Central first"
  exit 1
fi

mkdir -p target/geo-classes
"$JDK/bin/javac" -cp "$CP" -d target/geo-classes \
  tools/geo/Oracle.java \
  tools/geo/org/apache/lucene/geo/Shapes.java || exit 1

cargo run --quiet --offline --example geo_oracle -- --generate > target/geo-cases.txt || exit 1

"$JDK/bin/java" -cp "target/geo-classes:$CP" Oracle < target/geo-cases.txt \
  > target/geo.java.out || exit 1

cargo run --quiet --offline --example geo_oracle -- --compare target/geo-cases.txt target/geo.java.out
