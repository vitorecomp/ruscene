/*
 * Diffs ruscene's numeric point fields against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line, exactly like tools/document/InetPointOracle.java.
 * The Rust side replays the same script, and numeric_point_oracle.sh diffs the two.
 *
 * A `doc` line starts a document, a `field` line adds one points field to it
 * (`field <name> <type> <v1> <v2> ...`), and a `query` line is answered against
 * every document added so far. Hit answers are comma-joined document ids;
 * `pack`/`nextup`/`nextdown` answers are lowercase hex of the packed value, and
 * `decode` answers are the decoded value's raw bits in hex.
 */
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.DoublePoint;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.FloatPoint;
import org.apache.lucene.document.IntPoint;
import org.apache.lucene.document.LongPoint;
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

public final class NumericPointOracle {
  private NumericPointOracle() {}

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
    String[] values = Arrays.copyOfRange(p, 3, p.length);
    switch (p[2]) {
      case "i":
        return new IntPoint(name, ints(values));
      case "l":
        return new LongPoint(name, longs(values));
      case "f":
        return new FloatPoint(name, floats(values));
      case "d":
        return new DoublePoint(name, doubles(values));
      default:
        throw new IllegalArgumentException("unknown type " + p[2]);
    }
  }

  private static String query(String[] p) throws Exception {
    switch (p[1]) {
      case "pack":
        return pack(p[2], Arrays.copyOfRange(p, 3, p.length));
      case "decode":
        return decode(p[2], p[3]);
      case "nextup":
        return step(p[2], p[3], true);
      case "nextdown":
        return step(p[2], p[3], false);
      default:
        break;
    }

    flush();
    String field = p[2];
    String type = p[3];
    Query q;
    switch (p[1]) {
      case "exact":
        q = exact(field, type, p[4]);
        break;
      case "range":
        q = range(field, type, p[4], p[5]);
        break;
      case "rangedims":
        q = rangeDims(field, type, p[4].split(","), p[5].split(","));
        break;
      case "set":
        q = set(field, type, Arrays.copyOfRange(p, 4, p.length));
        break;
      default:
        throw new IllegalArgumentException("unknown query " + p[1]);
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

  private static Query exact(String field, String type, String value) {
    switch (type) {
      case "i":
        return IntPoint.newExactQuery(field, Integer.parseInt(value));
      case "l":
        return LongPoint.newExactQuery(field, Long.parseLong(value));
      case "f":
        return FloatPoint.newExactQuery(field, Float.parseFloat(value));
      case "d":
        return DoublePoint.newExactQuery(field, Double.parseDouble(value));
      default:
        throw new IllegalArgumentException("unknown type " + type);
    }
  }

  private static Query range(String field, String type, String lower, String upper) {
    switch (type) {
      case "i":
        return IntPoint.newRangeQuery(field, Integer.parseInt(lower), Integer.parseInt(upper));
      case "l":
        return LongPoint.newRangeQuery(field, Long.parseLong(lower), Long.parseLong(upper));
      case "f":
        return FloatPoint.newRangeQuery(field, Float.parseFloat(lower), Float.parseFloat(upper));
      case "d":
        return DoublePoint.newRangeQuery(field, Double.parseDouble(lower), Double.parseDouble(upper));
      default:
        throw new IllegalArgumentException("unknown type " + type);
    }
  }

  private static Query rangeDims(String field, String type, String[] lower, String[] upper) {
    switch (type) {
      case "i":
        return IntPoint.newRangeQuery(field, ints(lower), ints(upper));
      case "f":
        return FloatPoint.newRangeQuery(field, floats(lower), floats(upper));
      default:
        throw new IllegalArgumentException("unknown type " + type);
    }
  }

  private static Query set(String field, String type, String[] values) {
    switch (type) {
      case "i":
        return IntPoint.newSetQuery(field, ints(values));
      case "l":
        return LongPoint.newSetQuery(field, longs(values));
      case "f":
        return FloatPoint.newSetQuery(field, floats(values));
      case "d":
        return DoublePoint.newSetQuery(field, doubles(values));
      default:
        throw new IllegalArgumentException("unknown type " + type);
    }
  }

  private static String pack(String type, String[] values) {
    switch (type) {
      case "i":
        return hex(bytesOf(IntPoint.pack(ints(values))));
      case "l":
        return hex(bytesOf(LongPoint.pack(longs(values))));
      case "f":
        return hex(bytesOf(FloatPoint.pack(floats(values))));
      case "d":
        return hex(bytesOf(DoublePoint.pack(doubles(values))));
      default:
        throw new IllegalArgumentException("unknown type " + type);
    }
  }

  private static String decode(String type, String hexText) {
    byte[] bytes = unhex(hexText);
    switch (type) {
      case "i":
        return String.format("%08x", IntPoint.decodeDimension(bytes, 0));
      case "l":
        return String.format("%016x", LongPoint.decodeDimension(bytes, 0));
      case "f":
        return String.format("%08x", Float.floatToIntBits(FloatPoint.decodeDimension(bytes, 0)));
      case "d":
        return String.format(
            "%016x", Double.doubleToLongBits(DoublePoint.decodeDimension(bytes, 0)));
      default:
        throw new IllegalArgumentException("unknown type " + type);
    }
  }

  private static String step(String type, String value, boolean up) {
    switch (type) {
      case "f":
        {
          byte[] buffer = new byte[Float.BYTES];
          float next = up ? FloatPoint.nextUp(Float.parseFloat(value))
              : FloatPoint.nextDown(Float.parseFloat(value));
          FloatPoint.encodeDimension(next, buffer, 0);
          return hex(buffer);
        }
      case "d":
        {
          byte[] buffer = new byte[Double.BYTES];
          double next = up ? DoublePoint.nextUp(Double.parseDouble(value))
              : DoublePoint.nextDown(Double.parseDouble(value));
          DoublePoint.encodeDimension(next, buffer, 0);
          return hex(buffer);
        }
      default:
        throw new IllegalArgumentException("unknown type " + type);
    }
  }

  private static int[] ints(String[] values) {
    int[] out = new int[values.length];
    for (int i = 0; i < values.length; i++) {
      out[i] = Integer.parseInt(values[i]);
    }
    return out;
  }

  private static long[] longs(String[] values) {
    long[] out = new long[values.length];
    for (int i = 0; i < values.length; i++) {
      out[i] = Long.parseLong(values[i]);
    }
    return out;
  }

  private static float[] floats(String[] values) {
    float[] out = new float[values.length];
    for (int i = 0; i < values.length; i++) {
      out[i] = Float.parseFloat(values[i]);
    }
    return out;
  }

  private static double[] doubles(String[] values) {
    double[] out = new double[values.length];
    for (int i = 0; i < values.length; i++) {
      out[i] = Double.parseDouble(values[i]);
    }
    return out;
  }

  private static byte[] bytesOf(BytesRef ref) {
    return Arrays.copyOf(ref.bytes, ref.length);
  }

  private static String hex(byte[] bytes) {
    StringBuilder sb = new StringBuilder();
    for (byte b : bytes) {
      sb.append(String.format("%02x", b & 0xff));
    }
    return sb.toString();
  }

  private static byte[] unhex(String text) {
    byte[] out = new byte[text.length() / 2];
    for (int i = 0; i < out.length; i++) {
      out[i] = (byte) Integer.parseInt(text.substring(i * 2, i * 2 + 2), 16);
    }
    return out;
  }
}
