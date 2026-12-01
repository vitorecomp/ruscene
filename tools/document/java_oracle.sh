#!/bin/sh
# Diffs ruscene's document-layer shape encoding against Lucene's own.
#
# Compiles tools/document/Oracle.java against the real lucene-core jar, feeds
# both it and the Rust port the same generated script of cases, and diffs the
# results each one returns. Every result is an integer, so any difference is a
# porting bug with nothing to attribute to floating point.
#
# Usage: sh tools/document/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JDK=target/jdk-21.0.13.1+2
CP=target/lucene-jar/lucene-core-10.6.0.jar

if [ ! -f "$CP" ]; then
  echo "missing $CP — download lucene-core from Maven Central first"
  exit 1
fi

mkdir -p target/document-classes
"$JDK/bin/javac" -cp "$CP" -d target/document-classes \
  tools/document/Oracle.java \
  tools/document/org/apache/lucene/document/ShapeBridge.java \
  tools/geo/org/apache/lucene/geo/Shapes.java || exit 1

cargo run --quiet --offline --example document_oracle -- --generate \
  > target/document-cases.txt || exit 1

"$JDK/bin/java" -cp "target/document-classes:$CP" Oracle < target/document-cases.txt \
  > target/document.java.out || exit 1

cargo run --quiet --offline --example document_oracle -- \
  --compare target/document-cases.txt target/document.java.out
