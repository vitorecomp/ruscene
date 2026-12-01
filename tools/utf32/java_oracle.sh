#!/bin/sh
# Diffs the Rust `Utf32ToUtf8` port against Lucene's own UTF32ToUTF8.
#
# Each side converts the same code point ranges and reports which probe byte
# sequences the UTF-8 automaton accepts. The probe lists are the interesting
# boundaries: the ASCII edge, the length-2/3/4 boundaries in both directions,
# the overlong encodings, the surrogate gap and the code point maximum.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$ROOT"

JAVA=target/jdk-21.0.13.1+2/bin/java
JAVAC=target/jdk-21.0.13.1+2/bin/javac
CORE=target/lucene-jar/lucene-core-10.6.0.jar
CLASSES=target/utf32-classes

if [ ! -f "$CORE" ]; then
  echo "missing $CORE" >&2
  exit 1
fi

mkdir -p "$CLASSES"
"$JAVAC" -cp "$CORE" -d "$CLASSES" tools/utf32/Utf32Oracle.java
cargo build --offline --quiet --example utf32_oracle

# Each case is "<start> <end>" followed by the probe byte sequences.
run_case() {
  range=$1
  shift
  "$JAVA" -cp "$CORE:$CLASSES" Utf32Oracle $range "$@" > target/utf32.java.out
  cargo run --offline --quiet --example utf32_oracle -- $range "$@" > target/utf32.rust.out
  if diff -u target/utf32.java.out target/utf32.rust.out; then
    echo "identical: $range"
  else
    echo "DIFFER: $range" >&2
    exit 1
  fi
}

# Every code point, exercising each UTF-8 length boundary and every overlong and
# invalid lead the conversion has to decide on.
run_case "0 1114111" \
  "00" "01" "7F" "80" "C2 80" "C0 80" "C1 BF" "DF BF" "E0 80 80" "E0 9F BF" \
  "E0 A0 80" "ED 9F BF" "ED A0 80" "EF BF BF" "F0 80 80 80" "F0 8F BF BF" \
  "F0 90 80 80" "F3 BF BF BF" "F4 8F BF BF" "F4 90 80 80" "F5 80 80 80" \
  "E2 82" "E2 82 AC" "F0 9F 98 80"

# The Latin-1 range, both ends of the length-2 encoding.
run_case "128 255" \
  "C2 80" "C2 81" "C3 BF" "C3 C0" "C1 BF" "80" "C2" "C2 80 80"

# A single code point in the middle of each UTF-8 length.
run_case "233 233" "C3 A9" "C3 AA" "C3 A8" "C2 80"
run_case "8364 8364" "E2 82 AC" "E2 82 AD" "C2 80"
run_case "128512 128512" "F0 9F 98 80" "F0 9F 98 81" "F0 9F 98"

# The whole ASCII range, one byte wide on both sides.
run_case "0 127" "00" "41" "7F" "80" "C2 80"

echo "all cases identical"
