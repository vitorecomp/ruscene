#!/bin/sh
# Turns the KStem corpus and the Java oracle output into the checked-in
# regression fixture:
#   tests/data/kstem/voc.txt    — inputs (stride-sampled)
#   tests/data/kstem/output.txt — expected stems (Lucene's own KStemmer)
#
# Run tools/kstem/java_oracle.sh first: it writes target/kstem/corpus.txt and
# target/kstem/java_out.txt.
#
# Usage: sh tools/kstem/build_fixtures.sh
set -u
cd "$(dirname "$0")/../.." || exit 1

CORPUS=target/kstem/corpus.txt
JAVA=target/kstem/java_out.txt
OUT=tests/data/kstem
CAP=10000

[ -s "$CORPUS" ] || { echo "missing $CORPUS; run tools/kstem/java_oracle.sh"; exit 1; }
[ -s "$JAVA" ] || { echo "missing $JAVA; run tools/kstem/java_oracle.sh"; exit 1; }

n=$(grep -c '' "$CORPUS")
k=$(( (n + CAP - 1) / CAP ))
[ "$k" -lt 1 ] && k=1

mkdir -p "$OUT"
sed -n "1~${k}p" "$CORPUS" > "$OUT/voc.txt"
sed -n "1~${k}p" "$JAVA" > "$OUT/output.txt"

a=$(grep -c '' "$OUT/voc.txt")
b=$(grep -c '' "$OUT/output.txt")
if [ "$a" != "$b" ]; then
  echo "sampled line counts differ ($a vs $b)"; exit 1
fi
printf 'kstem: %s words -> %s sampled (stride %s)\n' "$n" "$a" "$k"
