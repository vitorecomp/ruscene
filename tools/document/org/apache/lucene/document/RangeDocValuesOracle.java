/*
 * Diffs ruscene's range doc values against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line. The Rust side replays the same script, and
 * range_doc_values_oracle.sh diffs the two.
 *
 * A `field` line adds one range to the current document; the queries are
 * answered against every document added so far. Each range is `<field> <kind>
 * <min0> <max0> [<min1> <max1> ...]`; an `int` or `long` value is decimal and a
 * `float` or `double` one is the lowercase hex of its IEEE-754 bits. Every shape
 * gets its own field name, because a field's binary doc values must all be the
 * same width:
 *
 *   field <field> <kind> <min0> <max0> [<min1> <max1> ...]
 *   query <field> <kind> <min0> <max0> [<min1> <max1> ...]
 *
 * A query answers with its matching document ids, ascending.
 */
import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.DoubleRangeDocValuesField;
import org.apache.lucene.document.FloatRangeDocValuesField;
import org.apache.lucene.document.IntRangeDocValuesField;
import org.apache.lucene.document.LongRangeDocValuesField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

public final class RangeDocValuesOracle {
  private RangeDocValuesOracle() {}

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
      case "int":
        document.add(new IntRangeDocValuesField(field, ints(p, true), ints(p, false)));
        break;
      case "long":
        document.add(new LongRangeDocValuesField(field, longs(p, true), longs(p, false)));
        break;
      case "float":
        document.add(new FloatRangeDocValuesField(field, floats(p, true), floats(p, false)));
        break;
      case "double":
        document.add(new DoubleRangeDocValuesField(field, doubles(p, true), doubles(p, false)));
        break;
      default:
        throw new IllegalArgumentException("unknown kind " + p[2]);
    }
  }

  private static Query query(String[] p) {
    String field = p[1];
    switch (p[2]) {
      case "int":
        return IntRangeDocValuesField.newSlowIntersectsQuery(field, ints(p, true), ints(p, false));
      case "long":
        return LongRangeDocValuesField.newSlowIntersectsQuery(field, longs(p, true), longs(p, false));
      case "float":
        return FloatRangeDocValuesField.newSlowIntersectsQuery(
            field, floats(p, true), floats(p, false));
      case "double":
        return DoubleRangeDocValuesField.newSlowIntersectsQuery(
            field, doubles(p, true), doubles(p, false));
      default:
        throw new IllegalArgumentException("unknown kind " + p[2]);
    }
  }

  private static int[] ints(String[] p, boolean min) {
    int dims = (p.length - 3) / 2;
    int[] out = new int[dims];
    for (int dim = 0; dim < dims; dim++) {
      out[dim] = Integer.parseInt(p[3 + 2 * dim + (min ? 0 : 1)]);
    }
    return out;
  }

  private static long[] longs(String[] p, boolean min) {
    int dims = (p.length - 3) / 2;
    long[] out = new long[dims];
    for (int dim = 0; dim < dims; dim++) {
      out[dim] = Long.parseLong(p[3 + 2 * dim + (min ? 0 : 1)]);
    }
    return out;
  }

  private static float[] floats(String[] p, boolean min) {
    int dims = (p.length - 3) / 2;
    float[] out = new float[dims];
    for (int dim = 0; dim < dims; dim++) {
      out[dim] = Float.intBitsToFloat(Integer.parseUnsignedInt(p[3 + 2 * dim + (min ? 0 : 1)], 16));
    }
    return out;
  }

  private static double[] doubles(String[] p, boolean min) {
    int dims = (p.length - 3) / 2;
    double[] out = new double[dims];
    for (int dim = 0; dim < dims; dim++) {
      out[dim] = Double.longBitsToDouble(Long.parseUnsignedLong(p[3 + 2 * dim + (min ? 0 : 1)], 16));
    }
    return out;
  }
}
