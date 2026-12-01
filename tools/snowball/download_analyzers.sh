#!/bin/sh
# Downloads the Lucene analyzer sources (and their default stop word lists) for
# the languages whose Snowball stemmer has been ported, into target/analyzers/.
set -u
cd "$(dirname "$0")/../.." || exit 1
B=https://raw.githubusercontent.com/apache/lucene/main/lucene/analysis/common/src
D=target/analyzers
mkdir -p "$D"

# dir:ClassBase pairs (Lucene's package directory : analyzer class).
LANGS="hy:Armenian eu:Basque ca:Catalan da:Danish nl:Dutch eo:Esperanto \
et:Estonian fi:Finnish fr:French de:German hu:Hungarian ga:Irish it:Italian \
lt:Lithuanian ne:Nepali no:Norwegian ro:Romanian ru:Russian sr:Serbian \
es:Spanish sv:Swedish ta:Tamil tr:Turkish yi:Yiddish"

for spec in $LANGS; do
  dir=${spec%%:*}
  cls=${spec##*:}
  code=$(curl -s -o "$D/$cls"Analyzer.java -w '%{http_code}' \
    "$B/java/org/apache/lucene/analysis/$dir/$cls"Analyzer.java)
  scode=$(curl -s -o "$D/$dir.stopwords.txt" -w '%{http_code}' \
    "$B/resources/org/apache/lucene/analysis/$dir/stopwords.txt")
  scode2=$(curl -s -o "$D/$dir.stoptags.txt" -w '%{http_code}' \
    "$B/resources/org/apache/lucene/analysis/$dir/stopwords_*.txt")
  printf '%-12s %s java=%-3s stop=%-3s\n' "$dir" "$cls" "$code" "$scode"
done
