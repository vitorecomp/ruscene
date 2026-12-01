/*
 * Diffs ruscene's binary points against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line. The Rust side replays the same script, and
 * binary_point_oracle.sh diffs the two.
 *
 * A `doc` line starts a document; a `field` line adds one binary point field
 * (`field <name> <dimhex>...`); a `query` line is answered against every
 * document added so far:
 *
 *   query exact  <name> <hex>
 *   query range  <name> <lohex> <hihex>
 *   query ranged <name> <lohex,lohex,...> <hihex,hihex,...>
 *   query set    <name> <hex> <hex>...
 *
 * Answers are comma-joined document ids.
 */
import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.BinaryPoint;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

public final class BinaryPointOracle {
  private BinaryPointOracle() {}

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
    byte[][] point = new byte[p.length - 2][];
    for (int i = 2; i < p.length; i++) {
      point[i - 2] = decodeHex(p[i]);
    }
    return new BinaryPoint(p[1], point);
  }

  private static String query(String[] p) throws Exception {
    flush();
    String name = p[2];
    Query q;
    switch (p[1]) {
      case "exact":
        q = BinaryPoint.newExactQuery(name, decodeHex(p[3]));
        break;
      case "range":
        q = BinaryPoint.newRangeQuery(name, decodeHex(p[3]), decodeHex(p[4]));
        break;
      case "ranged":
        q = BinaryPoint.newRangeQuery(name, decodeCsv(p[3]), decodeCsv(p[4]));
        break;
      case "set":
        {
          byte[][] values = new byte[p.length - 3][];
          for (int i = 3; i < p.length; i++) {
            values[i - 3] = decodeHex(p[i]);
          }
          q = BinaryPoint.newSetQuery(name, values);
          break;
        }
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

  private static byte[][] decodeCsv(String csv) {
    String[] parts = csv.split(",");
    byte[][] out = new byte[parts.length][];
    for (int i = 0; i < parts.length; i++) {
      out[i] = decodeHex(parts[i]);
    }
    return out;
  }

  private static byte[] decodeHex(String hex) {
    byte[] out = new byte[hex.length() / 2];
    for (int i = 0; i < out.length; i++) {
      out[i] = (byte) Integer.parseInt(hex.substring(i * 2, i * 2 + 2), 16);
    }
    return out;
  }
}
