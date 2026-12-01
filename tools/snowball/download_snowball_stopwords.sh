#!/bin/sh
# Downloads the default stop word lists the Snowball-based analyzers use. Lucene
# keeps these next to `SnowballFilter`, named `<language>_stop.txt`.
set -u
cd "$(dirname "$0")/../.." || exit 1
B=https://raw.githubusercontent.com/apache/lucene/main/lucene/analysis/common/src/resources/org/apache/lucene/analysis/snowball
D=target/analyzers
mkdir -p "$D"
for s in danish dutch finnish french german hungarian irish italian norwegian russian spanish swedish; do
  code=$(curl -s -o "$D/snowball.$s.stop.txt" -w '%{http_code}' "$B/${s}_stop.txt")
  printf '%-10s %s lines=%s\n' "$s" "$code" "$(grep -c '' "$D/snowball.$s.stop.txt")"
done
