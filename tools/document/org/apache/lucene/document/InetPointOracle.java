/*
 * Diffs ruscene's InetAddressPoint queries against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line, exactly like tools/document/QueryOracle.java.
 * The Rust side replays the same script, and inet_point_oracle.sh diffs the two.
 *
 * A `doc` line starts a document, a `field` line adds one indexed address to
 * it, and a `query` line is answered against every document added so far. A hit
 * answer is a comma-joined set of document ids; an `encode`/`nextUp`/`nextDown`
 * answer is lowercase hex of the 16-byte encoding.
 */
import java.net.InetAddress;
import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.InetAddressPoint;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

public final class InetPointOracle {
  private InetPointOracle() {}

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
        pending.add(new InetAddressPoint("address", InetAddress.getByName(p[1])));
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

  private static String query(String[] p) throws Exception {
    switch (p[1]) {
      case "encode":
        return hex(InetAddressPoint.encode(InetAddress.getByName(p[2])));
      case "nextUp":
        return hex(InetAddressPoint.encode(InetAddressPoint.nextUp(InetAddress.getByName(p[2]))));
      case "nextDown":
        return hex(InetAddressPoint.encode(InetAddressPoint.nextDown(InetAddress.getByName(p[2]))));
      default:
        break;
    }

    flush();
    Query q;
    switch (p[1]) {
      case "exact":
        q = InetAddressPoint.newExactQuery("address", InetAddress.getByName(p[2]));
        break;
      case "prefix":
        q =
            InetAddressPoint.newPrefixQuery(
                "address", InetAddress.getByName(p[2]), Integer.parseInt(p[3]));
        break;
      case "range":
        q =
            InetAddressPoint.newRangeQuery(
                "address", InetAddress.getByName(p[2]), InetAddress.getByName(p[3]));
        break;
      case "set":
        {
          InetAddress[] values = new InetAddress[p.length - 2];
          for (int i = 2; i < p.length; i++) {
            values[i - 2] = InetAddress.getByName(p[i]);
          }
          q = InetAddressPoint.newSetQuery("address", values);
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

  private static String hex(byte[] bytes) {
    StringBuilder sb = new StringBuilder();
    for (byte b : bytes) {
      sb.append(String.format("%02x", b & 0xff));
    }
    return sb.toString();
  }
}
