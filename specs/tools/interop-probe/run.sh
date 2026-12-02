#!/usr/bin/env bash
# Interchange probe: writes an index with ruscene and with Java Lucene 10.6.0, and opens each
# one with the other implementation.
#
# The probe uses three variants of the same 1,000 documents: basic with one file per format,
# basic with compound files, and rich (doc values and a point added). For each variant it runs
# four checks:
#
#   forward    ruscene writes the index, Java's CheckIndex checks it
#   reverse    Java writes the index, ruscene opens it and reads a term and a stored field
#   self-rust  ruscene reads the index it wrote itself (control)
#   self-java  Java's CheckIndex checks the index Java wrote (control)
#
# It prints one line per check, with the first failure of each failing check. The probe stops
# at the first failure of a check. It does not compare file contents.
#
# Usage: specs/tools/interop-probe/run.sh
#
# Needs: cargo, a JDK of version 21 or newer, and, on the first run, curl and network access
# to Maven Central.
#
# Environment:
#   RUSCENE_ROOT  the ruscene checkout to test (default: the repository that holds this script)
#   PROBE_WORK    work directory (default: $RUSCENE_ROOT/target/interop-probe)
#   LUCENE_JARS   directory that holds lucene-core-10.6.0.jar (default:
#                 $RUSCENE_ROOT/target/lucene-jar; the jar is downloaded when it is missing)
#   JAVA_HOME     the JDK to use (default: java and javac on PATH, then target/jdk-21.0.13.1+2,
#                 the location the oracle scripts under tools/ use)
#
# Exit status: 0 when every check passes, 1 when a check fails, 2 when the probe cannot run.
#
# FullIndex.java is compiled but not run. It writes the index from which the file inventory of
# specs/05-formats.md was read:
#   java -cp "$PROBE_WORK/classes:$LUCENE_JARS/lucene-core-10.6.0.jar" FullIndex <directory> nocfs

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="${RUSCENE_ROOT:-$(cd "$HERE/../../.." && pwd)}"
WORK="${PROBE_WORK:-$ROOT/target/interop-probe}"
JARS="${LUCENE_JARS:-$ROOT/target/lucene-jar}"

LUCENE_VERSION=10.6.0
CORE_JAR="$JARS/lucene-core-$LUCENE_VERSION.jar"
CORE_JAR_URL="https://repo1.maven.org/maven2/org/apache/lucene/lucene-core/$LUCENE_VERSION/lucene-core-$LUCENE_VERSION.jar"
CORE_JAR_SHA256=211424f423ff1afeb891095c2142a20a572e545906251f28b8faaa408d01f934

die() {
  echo "interop-probe: $*" >&2
  exit 2
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# Tools.
if [ -n "${JAVA_HOME:-}" ] && [ -x "$JAVA_HOME/bin/javac" ]; then
  JAVA="$JAVA_HOME/bin/java"
  JAVAC="$JAVA_HOME/bin/javac"
elif command -v javac >/dev/null 2>&1 && command -v java >/dev/null 2>&1; then
  JAVA="$(command -v java)"
  JAVAC="$(command -v javac)"
elif [ -x "$ROOT/target/jdk-21.0.13.1+2/bin/javac" ]; then
  JAVA="$ROOT/target/jdk-21.0.13.1+2/bin/java"
  JAVAC="$ROOT/target/jdk-21.0.13.1+2/bin/javac"
else
  die "no JDK found: set JAVA_HOME to a JDK of version 21 or newer"
fi
java_version="$("$JAVA" -XshowSettings:properties -version 2>&1 \
  | sed -n 's/^ *java\.specification\.version = //p' | head -n 1)"
case "$java_version" in
  '' | 1.*) die "Lucene $LUCENE_VERSION needs Java 21 or newer, and $JAVA is older" ;;
esac
[ "$java_version" -ge 21 ] \
  || die "Lucene $LUCENE_VERSION needs Java 21 or newer, and $JAVA is Java $java_version"
command -v cargo >/dev/null 2>&1 || die "cargo not found"
[ -f "$ROOT/Cargo.toml" ] || die "$ROOT is not a ruscene checkout"

# The reference jar.
mkdir -p "$WORK" "$JARS"
if [ ! -f "$CORE_JAR" ]; then
  command -v curl >/dev/null 2>&1 || die "$CORE_JAR is missing and curl is not available"
  echo "downloading lucene-core-$LUCENE_VERSION.jar from Maven Central"
  curl -fsSL -o "$CORE_JAR.part" "$CORE_JAR_URL" || die "the download failed"
  mv "$CORE_JAR.part" "$CORE_JAR"
fi
[ "$(sha256_of "$CORE_JAR")" = "$CORE_JAR_SHA256" ] \
  || die "$CORE_JAR does not have the checksum of the released jar"

# The Java side.
CLASSES="$WORK/classes"
rm -rf "$CLASSES"
mkdir -p "$CLASSES"
"$JAVAC" -nowarn -cp "$CORE_JAR" -d "$CLASSES" "$HERE/MakeIndex.java" "$HERE/FullIndex.java" \
  || die "javac failed"

# The Rust side: a throwaway package that depends on the checkout under test.
CRATE="$WORK/crate"
mkdir -p "$CRATE/src/bin"
cat >"$CRATE/Cargo.toml" <<EOF
[package]
name = "interop-probe"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
ruscene = { path = "$ROOT" }

# The empty table keeps Cargo from attaching this package to a workspace above it.
[workspace]
EOF
cp "$HERE/write_index.rs" "$HERE/read_index.rs" "$CRATE/src/bin/"
CARGO_TARGET_DIR="$WORK/target" cargo build --quiet --manifest-path "$CRATE/Cargo.toml" \
  || die "cargo build failed"
BIN="$WORK/target/debug"

INDEXES="$WORK/indexes"
LOGS="$WORK/logs"
rm -rf "$INDEXES" "$LOGS"
mkdir -p "$INDEXES" "$LOGS"

failures=0

report() {
  printf '%-10s %-12s %-5s %s\n' "$1" "$2" "$3" "$4"
}

# Prints the first failure in a log: the exception of CheckIndex, or the error of read_index.
first_failure() {
  { grep -m1 -E 'Exception|^ERROR' "$1" || echo "failed without a message, see $1"; } \
    | sed -e "s#$INDEXES/##g" -e 's/^[[:space:]]*//' | cut -c1-220
}

check_java() {
  local log="$LOGS/$1-$2.log"
  if "$JAVA" -ea -cp "$CORE_JAR" org.apache.lucene.index.CheckIndex "$3" >"$log" 2>&1; then
    report "$1" "$2" PASS "CheckIndex found no problem"
  else
    report "$1" "$2" FAIL "$(first_failure "$log")"
    failures=$((failures + 1))
  fi
}

check_rust() {
  local log="$LOGS/$1-$2.log"
  if "$BIN/read_index" "$3" >"$log" 2>&1; then
    report "$1" "$2" PASS "$(head -n 1 "$log")"
  else
    report "$1" "$2" FAIL "$(first_failure "$log")"
    failures=$((failures + 1))
  fi
}

echo "ruscene:  $ROOT ($(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo "no git revision"))"
echo "lucene:   $LUCENE_VERSION"
echo "java:     $("$JAVA" -version 2>&1 | grep -v '^Picked up' | head -n 1)"
echo
report CHECK VARIANT RESULT DETAIL

for variant in basic:nocfs basic:cfs rich:nocfs; do
  kind="${variant%%:*}"
  files="${variant##*:}"
  name="$kind-$files"
  mkdir -p "$INDEXES/ruscene-$name" "$INDEXES/java-$name"

  "$BIN/write_index" "$INDEXES/ruscene-$name" "$kind" "$files" \
    || die "ruscene could not write the $name index"
  "$JAVA" -cp "$CLASSES:$CORE_JAR" MakeIndex "$INDEXES/java-$name" "$kind" "$files" \
    >"$LOGS/make-$name.log" 2>&1 || die "Java could not write the $name index, see $LOGS/make-$name.log"

  check_java forward "$name" "$INDEXES/ruscene-$name"
  check_rust reverse "$name" "$INDEXES/java-$name"
  check_rust self-rust "$name" "$INDEXES/ruscene-$name"
  check_java self-java "$name" "$INDEXES/java-$name"
done

echo
if [ "$failures" -eq 0 ]; then
  echo "interop-probe: every check passed"
  exit 0
fi
echo "interop-probe: $failures of 12 checks failed. Logs are in $LOGS"
exit 1
