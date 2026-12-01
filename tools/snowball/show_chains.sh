#!/bin/sh
# Prints the createComponents body of each downloaded analyzer source.
cd "$(dirname "$0")/../.." || exit 1
for f in target/analyzers/*Analyzer.java; do
  echo "======== ${f##*/}"
  sed -n '/protected TokenStreamComponents createComponents/,/^  }/p' "$f" \
    | grep -vE '^[[:space:]]*(\*|/\*|//)' | grep -vE '^[[:space:]]*$'
done
