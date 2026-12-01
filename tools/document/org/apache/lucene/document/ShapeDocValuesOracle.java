/*
 * Diffs ruscene's shape doc values against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line. The Rust side replays the same script, and
 * shape_doc_values_oracle.sh diffs the two.
 *
 * A `field` line adds one shape to the current document; the queries are
 * answered against every document added so far. Every coordinate travels as the
 * hex of its IEEE-754 bits, so both sides see the same value:
 *
 *   field <field> polygon <check> <n> <lat> <lon> ...
 *   field <field> line <n> <lat> <lon> ...
 *   field <field> point <lat> <lon>
 *   field <field> xy_polygon <check> <n> <x> <y> ...
 *   field <field> xy_line <n> <x> <y> ...
 *   field <field> xy_point <x> <y>
 *   query <field> box <relation> <minLat> <maxLat> <minLon> <maxLon>
 *   query <field> xy_box <relation> <minX> <maxX> <minY> <maxY>
 *
 * `<relation>` is `intersects`, `within` or `disjoint`. A query answers with its
 * matching document ids, ascending.
 */
package org.apache.lucene.document;

import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.ShapeField.QueryRelation;
import org.apache.lucene.geo.Line;
import org.apache.lucene.geo.Polygon;
import org.apache.lucene.geo.XYLine;
import org.apache.lucene.geo.XYPolygon;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

public final class ShapeDocValuesOracle {
  private ShapeDocValuesOracle() {}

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

  private static void addField(Document document, String[] p) throws Exception {
    String field = p[1];
    switch (p[2]) {
      case "polygon":
        document.add(LatLonShape.createDocValueField(field, new Polygon(lats(p, 5), lons(p, 5))));
        break;
      case "line":
        document.add(LatLonShape.createDocValueField(field, new Line(lats(p, 4), lons(p, 4))));
        break;
      case "point":
        document.add(LatLonShape.createDocValueField(field, dbl(p[3]), dbl(p[4])));
        break;
      case "xy_polygon":
        document.add(XYShape.createDocValueField(field, new XYPolygon(xs(p, 5), ys(p, 5))));
        break;
      case "xy_line":
        document.add(XYShape.createDocValueField(field, new XYLine(xs(p, 4), ys(p, 4))));
        break;
      case "xy_point":
        document.add(XYShape.createDocValueField(field, flt(p[3]), flt(p[4])));
        break;
      default:
        throw new IllegalArgumentException("unknown field kind " + p[2]);
    }
  }

  private static Query query(String[] p) {
    String field = p[1];
    QueryRelation relation = relation(p[3]);
    switch (p[2]) {
      case "box":
        return LatLonShape.newSlowDocValuesBoxQuery(
            field, relation, dbl(p[4]), dbl(p[5]), dbl(p[6]), dbl(p[7]));
      case "xy_box":
        return XYShape.newSlowDocValuesBoxQuery(
            field, relation, flt(p[4]), flt(p[5]), flt(p[6]), flt(p[7]));
      default:
        throw new IllegalArgumentException("unknown query kind " + p[2]);
    }
  }

  private static QueryRelation relation(String name) {
    switch (name) {
      case "intersects":
        return QueryRelation.INTERSECTS;
      case "within":
        return QueryRelation.WITHIN;
      case "disjoint":
        return QueryRelation.DISJOINT;
      default:
        throw new IllegalArgumentException("unknown relation " + name);
    }
  }

  private static double[] lats(String[] p, int start) {
    int n = Integer.parseInt(p[start - 1]);
    double[] out = new double[n];
    for (int i = 0; i < n; i++) {
      out[i] = dbl(p[start + 2 * i]);
    }
    return out;
  }

  private static double[] lons(String[] p, int start) {
    int n = Integer.parseInt(p[start - 1]);
    double[] out = new double[n];
    for (int i = 0; i < n; i++) {
      out[i] = dbl(p[start + 2 * i + 1]);
    }
    return out;
  }

  private static float[] xs(String[] p, int start) {
    int n = Integer.parseInt(p[start - 1]);
    float[] out = new float[n];
    for (int i = 0; i < n; i++) {
      out[i] = flt(p[start + 2 * i]);
    }
    return out;
  }

  private static float[] ys(String[] p, int start) {
    int n = Integer.parseInt(p[start - 1]);
    float[] out = new float[n];
    for (int i = 0; i < n; i++) {
      out[i] = flt(p[start + 2 * i + 1]);
    }
    return out;
  }

  private static double dbl(String text) {
    return Double.longBitsToDouble(Long.parseUnsignedLong(text, 16));
  }

  private static float flt(String text) {
    return Float.intBitsToFloat(Integer.parseUnsignedInt(text, 16));
  }
}
