/*
 * Diffs ruscene's range fields against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line. The Rust side replays the same script, and
 * range_field_oracle.sh diffs the two.
 *
 * A `doc` line starts a document, a `field` line adds one range field to it
 * (`field <name> <type> <min csv> <max csv>`), and a `query` line is answered
 * against every document added so far
 * (`query <relation> <name> <type> <min csv> <max csv>`). Answers are
 * comma-joined document ids.
 */
import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.DoubleRange;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.FloatRange;
import org.apache.lucene.document.IntRange;
import org.apache.lucene.document.LongRange;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

public final class RangeFieldOracle {
  private RangeFieldOracle() {}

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
      } catch (Exception e) {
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
        pending.add(field(p));
        return "";
      case "query":
        return query(p);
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

  private static Field field(String[] p) {
    String name = p[1];
    switch (p[2]) {
      case "i":
        return new IntRange(name, ints(p[3]), ints(p[4]));
      case "l":
        return new LongRange(name, longs(p[3]), longs(p[4]));
      case "f":
        return new FloatRange(name, floats(p[3]), floats(p[4]));
      case "d":
        return new DoubleRange(name, doubles(p[3]), doubles(p[4]));
      default:
        throw new IllegalArgumentException("unknown type " + p[2]);
    }
  }

  private static String query(String[] p) throws Exception {
    flush();
    String name = p[2];
    Query q;
    switch (p[3]) {
      case "i":
        {
          int[] min = ints(p[4]);
          int[] max = ints(p[5]);
          switch (p[1]) {
            case "intersects":
              q = IntRange.newIntersectsQuery(name, min, max);
              break;
            case "within":
              q = IntRange.newWithinQuery(name, min, max);
              break;
            case "contains":
              q = IntRange.newContainsQuery(name, min, max);
              break;
            case "crosses":
              q = IntRange.newCrossesQuery(name, min, max);
              break;
            default:
              throw new IllegalArgumentException("unknown relation " + p[1]);
          }
          break;
        }
      case "l":
        {
          long[] min = longs(p[4]);
          long[] max = longs(p[5]);
          switch (p[1]) {
            case "intersects":
              q = LongRange.newIntersectsQuery(name, min, max);
              break;
            case "within":
              q = LongRange.newWithinQuery(name, min, max);
              break;
            case "contains":
              q = LongRange.newContainsQuery(name, min, max);
              break;
            case "crosses":
              q = LongRange.newCrossesQuery(name, min, max);
              break;
            default:
              throw new IllegalArgumentException("unknown relation " + p[1]);
          }
          break;
        }
      case "f":
        {
          float[] min = floats(p[4]);
          float[] max = floats(p[5]);
          switch (p[1]) {
            case "intersects":
              q = FloatRange.newIntersectsQuery(name, min, max);
              break;
            case "within":
              q = FloatRange.newWithinQuery(name, min, max);
              break;
            case "contains":
              q = FloatRange.newContainsQuery(name, min, max);
              break;
            case "crosses":
              q = FloatRange.newCrossesQuery(name, min, max);
              break;
            default:
              throw new IllegalArgumentException("unknown relation " + p[1]);
          }
          break;
        }
      case "d":
        {
          double[] min = doubles(p[4]);
          double[] max = doubles(p[5]);
          switch (p[1]) {
            case "intersects":
              q = DoubleRange.newIntersectsQuery(name, min, max);
              break;
            case "within":
              q = DoubleRange.newWithinQuery(name, min, max);
              break;
            case "contains":
              q = DoubleRange.newContainsQuery(name, min, max);
              break;
            case "crosses":
              q = DoubleRange.newCrossesQuery(name, min, max);
              break;
            default:
              throw new IllegalArgumentException("unknown relation " + p[1]);
          }
          break;
        }
      default:
        throw new IllegalArgumentException("unknown type " + p[3]);
    }

    DirectoryReader reader = DirectoryReader.open(WRITER);
    try {
      IndexSearcher searcher = new IndexSearcher(reader);
      TopDocs top = searcher.search(q, Integer.MAX_VALUE);
      List<Integer> docs = new ArrayList<>();
      for (ScoreDoc scoreDoc : top.scoreDocs) {
        docs.add(scoreDoc.doc);
      }
      docs.sort(Integer::compareTo);
      StringBuilder sb = new StringBuilder();
      for (int i = 0; i < docs.size(); i++) {
        if (i > 0) {
          sb.append(',');
        }
        sb.append(docs.get(i));
      }
      return sb.toString();
    } finally {
      reader.close();
    }
  }

  private static int[] ints(String csv) {
    String[] parts = csv.split(",");
    int[] out = new int[parts.length];
    for (int i = 0; i < parts.length; i++) {
      out[i] = Integer.parseInt(parts[i]);
    }
    return out;
  }

  private static long[] longs(String csv) {
    String[] parts = csv.split(",");
    long[] out = new long[parts.length];
    for (int i = 0; i < parts.length; i++) {
      out[i] = Long.parseLong(parts[i]);
    }
    return out;
  }

  private static float[] floats(String csv) {
    String[] parts = csv.split(",");
    float[] out = new float[parts.length];
    for (int i = 0; i < parts.length; i++) {
      out[i] = Float.parseFloat(parts[i]);
    }
    return out;
  }

  private static double[] doubles(String csv) {
    String[] parts = csv.split(",");
    double[] out = new double[parts.length];
    for (int i = 0; i < parts.length; i++) {
      out[i] = Double.parseDouble(parts[i]);
    }
    return out;
  }
}
