#!/bin/sh
# Downloads the Snowball reference vocabularies (voc.txt / output.txt) used to
# verify the generated stemmers, into tests/data/snowball/<lang>/.
set -u
cd "$(dirname "$0")/../.." || exit 1
B=https://raw.githubusercontent.com/snowballstem/snowball-data/master
for lang in arabic armenian basque catalan danish dutch esperanto estonian \
            finnish french german greek hindi hungarian indonesian irish italian \
            lithuanian nepali norwegian portuguese romanian russian serbian \
            spanish swedish tamil turkish yiddish; do
  d=tests/data/snowball/$lang
  mkdir -p "$d"
  code=$(curl -s -o "$d/voc.txt" -w '%{http_code}' "$B/$lang/voc.txt")
  code2=$(curl -s -o "$d/output.txt" -w '%{http_code}' "$B/$lang/output.txt")
  printf '%-14s voc=%s out=%s lines=%s\n' "$lang" "$code" "$code2" "$(wc -l < "$d/voc.txt")"
done
