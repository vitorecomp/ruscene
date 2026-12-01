#!/bin/sh
# Diffs ruscene's doc-values queries against Lucene's own.
#
# Compiles tools/document/org/apache/lucene/document/DocValuesQueryOracle.java
# against the real lucene-core jar, feeds both it and the Rust port the same
# generated script of documents and queries, and diffs the answers.
#
# Usage: sh tools/document/doc_values_query_oracle.sh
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
  tools/document/org/apache/lucene/document/DocValuesQueryOracle.java || exit 1

cargo run --quiet --offline --example doc_values_query_oracle -- --generate \
  > target/doc-values-query-cases.txt || exit 1

"$JDK/bin/java" -cp "target/document-classes:$CP" org.apache.lucene.document.DocValuesQueryOracle \
  < target/doc-values-query-cases.txt > target/doc-values-query.java.out || exit 1

cargo run --quiet --offline --example doc_values_query_oracle -- \
  --compare target/doc-values-query-cases.txt target/doc-values-query.java.out
