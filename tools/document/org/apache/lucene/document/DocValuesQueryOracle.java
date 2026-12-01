/*
 * Diffs ruscene's doc-values queries against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line. The Rust side replays the same script, and
 * doc_values_query_oracle.sh diffs the two.
 *
 * A `field` line adds one value to the current document; the queries are
 * answered against every document added so far. An i64 value is decimal, a
 * term is written as-is, and `*` in a sorted range is an unbounded end:
 *
 *   field <field> numeric <value>
 *   field <field> sorted_numeric <value>
 *   field <field> sorted <term>
 *   field <field> sorted_set <term>
 *   query <field> numeric_range <lower> <upper>
 *   query <field> numeric_exact <value>
 *   query <field> numeric_set <v1> [<v2> ...]
 *   query <field> sorted_range <lowerIncl> <lower> <upperIncl> <upper>
 *   query <field> sorted_exact <term>
 *   query <field> sorted_set <t1> [<t2> ...]
 *
 * A query answers with its matching document ids, ascending.
 */
package org.apache.lucene.document;

import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;
import org.apache.lucene.util.BytesRef;

public final class DocValuesQueryOracle {
  private DocValuesQueryOracle() {}

  private static final Directory DIR = new ByteBuffersDirectory();
  private static final IndexWriter WRITER;

  static {
    try {
      WRITER = new IndexWriter(DIR, new IndexWriterConfig());
    } catch (Exception e) {
      throw new RuntimeException(e);
    }
  }

  private static Document pending = null;

  public static void main(String[] args) throws Exception {
    java.io.BufferedReader in =
        new java.io.BufferedReader(new java.io.InputStreamReader(System.in));
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) {
        continue;
      }
      String[] p = line.split("\t", -1);
      String result;
      try {
        result = run(p);
      } catch (Throwable e) {
        result = "<error>";
      }
      System.out.println(line + " => " + result);
    }
  }

  private static String run(String[] p) throws Exception {
    switch (p[0]) {
      case "doc":
        flush();
        pending = new Document();
        return "";
      case "field":
        addField(pending, p);
        return "";
      case "query":
        return answer(p);
      default:
        throw new IllegalArgumentException("unknown command " + p[0]);
    }
  }

  private static void flush() throws Exception {
    if (pending == null) {
      return;
    }
    WRITER.addDocument(pending);
    pending = null;
  }

  private static String answer(String[] p) throws Exception {
    flush();
    DirectoryReader reader = DirectoryReader.open(WRITER);
    try {
      IndexSearcher searcher = new IndexSearcher(reader);
      Query q = query(p);
      TopDocs top = searcher.search(q, Integer.MAX_VALUE);
      List<ScoreDoc> docs = new ArrayList<>(List.of(top.scoreDocs));
      docs.sort((a, b) -> Integer.compare(a.doc, b.doc));
      StringBuilder sb = new StringBuilder();
      for (int i = 0; i < docs.size(); i++) {
        if (i > 0) {
          sb.append(',');
        }
        sb.append(docs.get(i).doc);
      }
      return sb.toString();
    } finally {
      reader.close();
    }
  }

  private static void addField(Document document, String[] p) {
    String field = p[1];
    switch (p[2]) {
      case "numeric":
        document.add(new NumericDocValuesField(field, Long.parseLong(p[3])));
        break;
      case "sorted_numeric":
        document.add(new SortedNumericDocValuesField(field, Long.parseLong(p[3])));
        break;
      case "sorted":
        document.add(new SortedDocValuesField(field, new BytesRef(p[3])));
        break;
      case "sorted_set":
        document.add(new SortedSetDocValuesField(field, new BytesRef(p[3])));
        break;
      default:
        throw new IllegalArgumentException("unknown field kind " + p[2]);
    }
  }

  private static Query query(String[] p) {
    String field = p[1];
    switch (p[2]) {
      case "numeric_range":
        return NumericDocValuesField.newSlowRangeQuery(
            field, Long.parseLong(p[3]), Long.parseLong(p[4]));
      case "numeric_exact":
        return NumericDocValuesField.newSlowExactQuery(field, Long.parseLong(p[3]));
      case "numeric_set":
        return NumericDocValuesField.newSlowSetQuery(field, longs(p, 3));
      case "sorted_range":
        return SortedSetDocValuesField.newSlowRangeQuery(
            field, bound(p[4]), bound(p[6]), Boolean.parseBoolean(p[3]), Boolean.parseBoolean(p[5]));
      case "sorted_exact":
        return SortedSetDocValuesField.newSlowExactQuery(field, new BytesRef(p[3]));
      case "sorted_set":
        return SortedSetDocValuesField.newSlowSetQuery(field, terms(p, 3));
      default:
        throw new IllegalArgumentException("unknown query kind " + p[2]);
    }
  }

  private static BytesRef bound(String text) {
    return "*".equals(text) ? null : new BytesRef(text);
  }

  private static long[] longs(String[] p, int start) {
    long[] out = new long[p.length - start];
    for (int i = 0; i < out.length; i++) {
      out[i] = Long.parseLong(p[start + i]);
    }
    return out;
  }

  private static List<BytesRef> terms(String[] p, int start) {
    List<BytesRef> out = new ArrayList<>();
    for (int i = start; i < p.length; i++) {
      out.add(new BytesRef(p[i]));
    }
    return out;
  }
}
