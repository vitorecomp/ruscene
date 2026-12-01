#!/bin/sh
# Compiles Lucene's own Snowball runtime + generated stemmers on a local JVM and
# diffs the stems against the Rust port over each language's reference
# vocabulary. Any difference is a porting bug (the oracle is Lucene's Java).
#
# Usage: sh target/java_oracle.sh [language ...]
set -u
cd "$(dirname "$0")/../.." || exit 1
JAVA=target/jdk-21.0.13.1+2/bin/java
JAVAC=target/jdk-21.0.13.1+2/bin/javac
EXT=target/java-src/ext
CLS=target/java-src/classes

LANGS="arabic armenian basque catalan danish dutch esperanto estonian finnish \
french german greek hindi hungarian indonesian irish italian lithuanian nepali \
norwegian portuguese romanian russian serbian spanish swedish tamil turkish yiddish"

# Map our snake_case language names to Lucene's class names.
class_of() {
  case "$1" in
    arabic) echo Arabic ;;
    armenian) echo Armenian ;;
    basque) echo Basque ;;
    catalan) echo Catalan ;;
    danish) echo Danish ;;
    dutch) echo Dutch ;;
    esperanto) echo Esperanto ;;
    estonian) echo Estonian ;;
    finnish) echo Finnish ;;
    french) echo French ;;
    german) echo German ;;
    greek) echo Greek ;;
    hindi) echo Hindi ;;
    hungarian) echo Hungarian ;;
    indonesian) echo Indonesian ;;
    irish) echo Irish ;;
    italian) echo Italian ;;
    lithuanian) echo Lithuanian ;;
    nepali) echo Nepali ;;
    norwegian) echo Norwegian ;;
    portuguese) echo Portuguese ;;
    romanian) echo Romanian ;;
    russian) echo Russian ;;
    serbian) echo Serbian ;;
    spanish) echo Spanish ;;
    swedish) echo Swedish ;;
    tamil) echo Tamil ;;
    turkish) echo Turkish ;;
    yiddish) echo Yiddish ;;
  esac
}

# The downloaded source file's base name (Lucene ships the French/Greek/
# Hungarian/Portuguese wrappers under a "Snowball" suffix).
file_of() {
  case "$1" in
    french) echo FrenchSnowball ;;
    greek) echo GreekSnowball ;;
    hungarian) echo HungarianSnowball ;;
    portuguese) echo PortugueseSnowball ;;
    *) class_of "$1" ;;
  esac
}

[ $# -gt 0 ] && LANGS="$*"

mkdir -p "$EXT" "$CLS"
for lang in $LANGS; do
  cls=$(class_of "$lang")
  cp "target/$(file_of "$lang")Stemmer.java" "$EXT/${cls}Stemmer.java"
done

"$JAVAC" -nowarn -d "$CLS" \
  target/java/org/tartarus/snowball/SnowballProgram.java \
  target/java/org/tartarus/snowball/Among.java \
  target/java/org/tartarus/snowball/CharArraySequence.java \
  target/java/org/tartarus/snowball/SnowballStemmer.java \
  "$EXT"/*.java target/java/Oracle.java || exit 1

fail=0
for lang in $LANGS; do
  cls=$(class_of "$lang")
  voc=tests/data/snowball/$lang/voc.txt
  if [ ! -s "$voc" ]; then
    echo "$lang: no reference vocabulary; skipping"
    continue
  fi
  "$JAVA" -cp "$CLS" Oracle "${cls}Stemmer" "$voc" > "target/$lang.java.out"
  cargo run --quiet --offline --example snowball_stem -- "$lang" "$voc" \
    > "target/$lang.rust.out" 2>/dev/null || { echo "$lang: rust run failed"; fail=1; continue; }
  if diff -q "target/$lang.java.out" "target/$lang.rust.out" > /dev/null; then
    printf '%-12s identical (%s stems)\n' "$lang" "$(wc -l < "$voc")"
  else
    n=$(diff "target/$lang.java.out" "target/$lang.rust.out" | grep -c '^<')
    printf '%-12s DIFFERS on %s stems\n' "$lang" "$n"
    diff "target/$lang.java.out" "target/$lang.rust.out" | head -8
    fail=1
  fi
done
exit $fail
