#!/bin/sh
# Compiles Lucene's own KStemmer on a local JVM and diffs its stems against the
# Rust port over a corpus built from the KStem head words plus the system word
# list. Any difference is a porting bug (the oracle is Lucene's Java).
#
# Usage: sh tools/kstem/java_oracle.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

JAVA=target/jdk-21.0.13.1+2/bin/java
JAVAC=target/jdk-21.0.13.1+2/bin/javac
PKG=org/apache/lucene/analysis/en
SRC=target/kstem/src/$PKG
CLS=target/kstem/classes
BASE=https://raw.githubusercontent.com/apache/lucene/main/lucene/analysis/common/src/java/$PKG

mkdir -p "$SRC" "$CLS"

# Fetch Lucene's KStem sources if they are not already around.
for f in KStemmer KStemData1 KStemData2 KStemData3 KStemData4 \
         KStemData5 KStemData6 KStemData7 KStemData8; do
  if [ ! -f "$SRC/$f.java" ]; then
    curl -s -o "$SRC/$f.java" "$BASE/$f.java"
  fi
done
cp tools/kstem/Oracle.java "$SRC/Oracle.java"

# KStemmer also needs CharArrayMap (core) and OpenStringBuilder (analysis/common).
COMMON=https://raw.githubusercontent.com/apache/lucene/main/lucene/analysis/common/src/java
mkdir -p target/kstem/src/org/apache/lucene/analysis/util
cp tools/kstem/CharArrayMap.java target/kstem/src/org/apache/lucene/analysis/CharArrayMap.java
[ -f target/kstem/src/org/apache/lucene/analysis/util/OpenStringBuilder.java ] || \
  curl -s -o target/kstem/src/org/apache/lucene/analysis/util/OpenStringBuilder.java \
    "$COMMON/org/apache/lucene/analysis/util/OpenStringBuilder.java"

echo "compiling..."
"$JAVAC" -sourcepath target/kstem/src -d "$CLS" "$SRC"/*.java || exit 1

# Corpus: the head words themselves (they exercise the dictionary) plus any
# system word list (it brings in inflected forms that exercise the endings).
CORPUS=target/kstem/corpus.txt
: > "$CORPUS"
for i in 1 2 3 4 5 6 7 8; do
  sed -n '/static final String\[\] data = {/,/};/p' "$SRC/KStemData$i.java" \
    | grep -o '"[^"]*"' | tr -d '"'
done >> "$CORPUS"
if [ -f /usr/share/dict/cracklib-small ]; then
  cat /usr/share/dict/cracklib-small >> "$CORPUS"
fi
sort -u "$CORPUS" -o "$CORPUS"
echo "corpus: $(wc -l < "$CORPUS") words"

echo "running java oracle..."
"$JAVA" -cp "$CLS" org.apache.lucene.analysis.en.Oracle \
  < "$CORPUS" > target/kstem/java_out.txt || exit 1

echo "running rust port..."
cargo run --quiet --offline --example kstem_stem -- "$CORPUS" \
  > target/kstem/rust_out.txt || exit 1

# Compare word-by-word; a line is only a mismatch when java and rust differ.
paste -d'|' "$CORPUS" target/kstem/java_out.txt target/kstem/rust_out.txt \
  > target/kstem/compare.txt
bad=$(grep -P -c -v '^([^|]*)\|([^|]*)\|\2$' target/kstem/compare.txt)
if [ "$bad" = "0" ]; then
  echo "OK: all $(wc -l < "$CORPUS") stems match Lucene"
else
  echo "MISMATCH: $bad of $(wc -l < "$CORPUS") stems differ"
  echo "word | java | rust"
  grep -P -v '^([^|]*)\|([^|]*)\|\2$' target/kstem/compare.txt | head -40
  exit 1
fi
