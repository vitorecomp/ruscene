#!/bin/sh
# Diffs ruscene's spatial queries against Lucene's own.
#
# Compiles tools/document/org/apache/lucene/document/QueryOracle.java against the
# real lucene-core jar, feeds both it and the Rust port the same generated script
# of documents and queries, and diffs the document-id sets each one returns.
#
# Usage: sh tools/document/spatial_query_oracle.sh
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
  tools/document/org/apache/lucene/document/QueryOracle.java \
  tools/geo/org/apache/lucene/geo/Shapes.java || exit 1

cargo run --quiet --offline --example spatial_query_oracle -- --generate \
  > target/spatial-query-cases.txt || exit 1

"$JDK/bin/java" -cp "target/document-classes:$CP" QueryOracle < target/spatial-query-cases.txt \
  > target/spatial-query.java.out || exit 1

cargo run --quiet --offline --example spatial_query_oracle -- \
  --compare target/spatial-query-cases.txt target/spatial-query.java.out
