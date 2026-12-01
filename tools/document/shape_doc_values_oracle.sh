#!/bin/sh
# Diffs ruscene's shape doc values against Lucene's own.
#
# Compiles tools/document/org/apache/lucene/document/ShapeDocValuesOracle.java
# against the real lucene-core jar, feeds both it and the Rust port the same
# generated script of documents and queries, and diffs the answers.
#
# The packed bytes are not byte-compatible between the two, so what is compared
# is the answer each gives to a box query, not the stored value.
#
# Usage: sh tools/document/shape_doc_values_oracle.sh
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
  tools/document/org/apache/lucene/document/ShapeDocValuesOracle.java || exit 1

cargo run --quiet --offline --example shape_doc_values_oracle -- --generate \
  > target/shape-doc-values-cases.txt || exit 1

"$JDK/bin/java" -cp "target/document-classes:$CP" org.apache.lucene.document.ShapeDocValuesOracle \
  < target/shape-doc-values-cases.txt > target/shape-doc-values.java.out || exit 1

cargo run --quiet --offline --example shape_doc_values_oracle -- \
  --compare target/shape-doc-values-cases.txt target/shape-doc-values.java.out
