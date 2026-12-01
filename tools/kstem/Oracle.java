package org.apache.lucene.analysis.en;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;

/**
 * Reads words (one per line) from stdin and writes Lucene's own KStem stem for
 * each to stdout. Used as the reference oracle for the Rust port in
 * {@code tools/kstem/java_oracle.sh}.
 */
public final class Oracle {
  public static void main(String[] args) throws Exception {
    KStemmer stemmer = new KStemmer();
    BufferedReader in =
        new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
    StringBuilder out = new StringBuilder();
    String line;
    while ((line = in.readLine()) != null) {
      out.append(stemmer.stem(line)).append('\n');
    }
    System.out.print(out);
  }
}
