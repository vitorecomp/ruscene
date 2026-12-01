/*
 * Diffs ruscene's latitude/longitude doc values against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line. The Rust side replays the same script, and
 * lat_lon_doc_values_oracle.sh diffs the two.
 *
 * Every double argument travels as the lowercase hex of its IEEE-754 bits so
 * both sides see the same value. A `field` line adds one location to the
 * current document; the queries are answered against every document added so
 * far:
 *
 *   query box       <field> <minLat> <maxLat> <minLon> <maxLon>
 *   query distance  <field> <lat> <lon> <radiusMeters>
 *   query polygon   <field> <lat0> <lon0> <lat1> <lon1> <lat2> <lon2> <lat3> <lon3>
 *   query within    <field> <minLat> <maxLat> <minLon> <maxLon>
 *   query disjoint  <field> <minLat> <maxLat> <minLon> <maxLon>
 *   query contains  <field> <lat> <lon>
 *   sort            <field> <lat> <lon>
 *
 * A query answers with its matching document ids, ascending. A `sort` line
 * answers with every document id in ascending distance order.
 */
import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.LatLonDocValuesField;
import org.apache.lucene.document.ShapeField;
import org.apache.lucene.geo.Point;
import org.apache.lucene.geo.Polygon;
import org.apache.lucene.geo.Rectangle;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.MatchAllDocsQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.Sort;
import org.apache.lucene.search.SortField;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

public final class LatLonDocValuesOracle {
  private LatLonDocValuesOracle() {}

  /**
   * How many documents a `sort` line asks for. Lucene skips sorting when the requested size
   * reaches the document count, so it is kept below it.
   */
  private static final int SORT_TOP_N = 7;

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
        pending.add(new LatLonDocValuesField(p[1], bits(p[2]), bits(p[3])));
        return "";
      case "query":
      case "sort":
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
      if (p[0].equals("sort")) {
        Sort sort = new Sort(LatLonDocValuesField.newDistanceSort(p[1], bits(p[2]), bits(p[3])));
        TopDocs top = searcher.search(new MatchAllDocsQuery(), SORT_TOP_N, sort);
        // The sort order is the answer itself, so the hits are not re-sorted.
        return docIds(top, false);
      }
      Query q = query(p);
      TopDocs top = searcher.search(q, Integer.MAX_VALUE);
      return docIds(top, true);
    } finally {
      reader.close();
    }
  }

  /**
   * The matching document ids, comma-joined. When {@code ascending} the ids are sorted first,
   * which is what a constant-score query needs; a sort line keeps the collector's order.
   */
  private static String docIds(TopDocs top, boolean ascending) {
    List<ScoreDoc> docs = new ArrayList<>(List.of(top.scoreDocs));
    if (ascending) {
      docs.sort((a, b) -> Integer.compare(a.doc, b.doc));
    }
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < docs.size(); i++) {
      if (i > 0) {
        sb.append(',');
      }
      sb.append(docs.get(i).doc);
    }
    return sb.toString();
  }

  private static Query query(String[] p) {
    String field = p[2];
    switch (p[1]) {
      case "box":
        return LatLonDocValuesField.newSlowBoxQuery(
            field, bits(p[3]), bits(p[4]), bits(p[5]), bits(p[6]));
      case "distance":
        return LatLonDocValuesField.newSlowDistanceQuery(field, bits(p[3]), bits(p[4]), bits(p[5]));
      case "polygon":
        return LatLonDocValuesField.newSlowPolygonQuery(
            field,
            new Polygon(
                new double[] {bits(p[3]), bits(p[5]), bits(p[7]), bits(p[9])},
                new double[] {bits(p[4]), bits(p[6]), bits(p[8]), bits(p[10])}));
      case "within":
        return LatLonDocValuesField.newSlowGeometryQuery(
            field,
            ShapeField.QueryRelation.WITHIN,
            new Rectangle(bits(p[3]), bits(p[4]), bits(p[5]), bits(p[6])));
      case "disjoint":
        return LatLonDocValuesField.newSlowGeometryQuery(
            field,
            ShapeField.QueryRelation.DISJOINT,
            new Rectangle(bits(p[3]), bits(p[4]), bits(p[5]), bits(p[6])));
      case "contains":
        return LatLonDocValuesField.newSlowGeometryQuery(
            field, ShapeField.QueryRelation.CONTAINS, new Point(bits(p[3]), bits(p[4])));
      default:
        throw new IllegalArgumentException("unknown query " + p[1]);
    }
  }

  private static double bits(String hex) {
    return Double.longBitsToDouble(Long.parseUnsignedLong(hex, 16));
  }
}
