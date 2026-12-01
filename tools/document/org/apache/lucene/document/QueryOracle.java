/*
 * Diffs ruscene's spatial queries against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => matches" line per line, exactly like tools/document/Oracle.java. The
 * Rust side replays the same script, and spatial_query_oracle.sh diffs the two.
 *
 * A `doc` line starts a document, a `field` line adds one indexable shape to
 * it, and a `query` line is answered against every document added so far.
 */
import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.LatLonPoint;
import org.apache.lucene.document.LatLonShape;
import org.apache.lucene.document.ShapeField;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.document.XYShape;
import org.apache.lucene.geo.Circle;
import org.apache.lucene.geo.Line;
import org.apache.lucene.geo.Polygon;
import org.apache.lucene.geo.SimpleWKTShapeParser;
import org.apache.lucene.geo.XYCircle;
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

public final class QueryOracle {
  private QueryOracle() {}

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
        field(p);
        return "";
      case "query":
        return query(p);
      default:
        throw new IllegalArgumentException("unknown command " + p[0]);
    }
  }

  private static void field(String[] p) throws Exception {
    if (pending == null) {
      throw new IllegalStateException("field before doc");
    }
    switch (p[1] + "/" + p[2]) {
      case "latLonShape/polygon":
        {
          Polygon polygon = polygon(p[3]);
          for (Field f :
              LatLonShape.createIndexableFields("shape", polygon, Boolean.parseBoolean(p[4]))) {
            pending.add(f);
          }
          return;
        }
      case "latLonShape/line":
        {
          for (Field f : LatLonShape.createIndexableFields("shape", line(p[3]))) {
            pending.add(f);
          }
          return;
        }
      case "latLonShape/point":
        {
          for (Field f :
              LatLonShape.createIndexableFields(
                  "shape", Double.parseDouble(p[3]), Double.parseDouble(p[4]))) {
            pending.add(f);
          }
          return;
        }
      case "latLonPoint/point":
        {
          pending.add(
              new LatLonPoint("shape", Double.parseDouble(p[3]), Double.parseDouble(p[4])));
          return;
        }
      case "xyShape/polygon":
        {
          XYPolygon polygon = org.apache.lucene.geo.Shapes.xyFromLonLat(p[3]);
          for (Field f :
              XYShape.createIndexableFields("shape", polygon, Boolean.parseBoolean(p[4]))) {
            pending.add(f);
          }
          return;
        }
      case "xyShape/line":
        {
          Line geometry = line(p[3]);
          XYLine xy = new XYLine(asFloats(geometry.getLons()), asFloats(geometry.getLats()));
          for (Field f : XYShape.createIndexableFields("shape", xy)) {
            pending.add(f);
          }
          return;
        }
      case "xyShape/point":
        {
          for (Field f :
              XYShape.createIndexableFields(
                  "shape", Float.parseFloat(p[3]), Float.parseFloat(p[4]))) {
            pending.add(f);
          }
          return;
        }
      case "xyPoint/point":
        {
          pending.add(
              new org.apache.lucene.document.XYPointField(
                  "shape", Float.parseFloat(p[3]), Float.parseFloat(p[4])));
          return;
        }
      default:
        throw new IllegalArgumentException("unknown field " + p[1] + "/" + p[2]);
    }
  }

  private static void flush() throws Exception {
    if (pending == null) {
      return;
    }
    pending.add(new StoredField("id", String.valueOf(WRITER.getDocStats().numDocs)));
    WRITER.addDocument(pending);
    pending = null;
  }

  private static String query(String[] p) throws Exception {
    flush();

    ShapeField.QueryRelation relation = relation(p[2]);
    Query q = buildQuery(p, relation);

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

  private static Query buildQuery(String[] p, ShapeField.QueryRelation relation) throws Exception {
    switch (p[1] + "/" + p[3]) {
      case "latLonPoint/box":
        return LatLonPoint.newBoxQuery(
            "shape",
            Double.parseDouble(p[4]),
            Double.parseDouble(p[5]),
            Double.parseDouble(p[6]),
            Double.parseDouble(p[7]));
      case "latLonPoint/distance":
        return LatLonPoint.newDistanceQuery(
            "shape",
            Double.parseDouble(p[4]),
            Double.parseDouble(p[5]),
            Double.parseDouble(p[6]));
      case "latLonPoint/polygon":
        return LatLonPoint.newGeometryQuery("shape", relation, polygon(p[4]));
      case "latLonPoint/multipolygon":
        {
          String[] wkts = p[4].split("#");
          Polygon[] polygons = new Polygon[wkts.length];
          for (int i = 0; i < wkts.length; i++) {
            polygons[i] = polygon(wkts[i]);
          }
          return LatLonPoint.newGeometryQuery("shape", relation, polygons);
        }
      case "latLonPoint/rectangle":
        return LatLonPoint.newGeometryQuery(
            "shape",
            relation,
            new org.apache.lucene.geo.Rectangle(
                Double.parseDouble(p[4]),
                Double.parseDouble(p[5]),
                Double.parseDouble(p[6]),
                Double.parseDouble(p[7])));
      case "latLonPoint/point":
        return LatLonPoint.newGeometryQuery(
            "shape",
            relation,
            new org.apache.lucene.geo.Point(Double.parseDouble(p[4]), Double.parseDouble(p[5])));
      case "xyPoint/box":
        return org.apache.lucene.document.XYPointField.newBoxQuery(
            "shape",
            Float.parseFloat(p[4]),
            Float.parseFloat(p[5]),
            Float.parseFloat(p[6]),
            Float.parseFloat(p[7]));
      case "xyPoint/distance":
        return org.apache.lucene.document.XYPointField.newDistanceQuery(
            "shape", Float.parseFloat(p[4]), Float.parseFloat(p[5]), Float.parseFloat(p[6]));
      case "xyPoint/polygon":
        return org.apache.lucene.document.XYPointField.newPolygonQuery(
            "shape", org.apache.lucene.geo.Shapes.xyFromLonLat(p[4]));
      case "xyPoint/multipolygon":
        {
          String[] wkts = p[4].split("#");
          XYPolygon[] polygons = new XYPolygon[wkts.length];
          for (int i = 0; i < wkts.length; i++) {
            polygons[i] = org.apache.lucene.geo.Shapes.xyFromLonLat(wkts[i]);
          }
          return org.apache.lucene.document.XYPointField.newPolygonQuery("shape", polygons);
        }
      case "latLonShape/box":
        return LatLonShape.newBoxQuery(
            "shape",
            relation,
            Double.parseDouble(p[4]),
            Double.parseDouble(p[5]),
            Double.parseDouble(p[6]),
            Double.parseDouble(p[7]));
      case "latLonShape/polygon":
        return LatLonShape.newPolygonQuery("shape", relation, polygon(p[4]));
      case "latLonShape/multipolygon":
        {
          String[] wkts = p[4].split("#");
          Polygon[] polygons = new Polygon[wkts.length];
          for (int i = 0; i < wkts.length; i++) {
            polygons[i] = polygon(wkts[i]);
          }
          return LatLonShape.newPolygonQuery("shape", relation, polygons);
        }
      case "latLonShape/line":
        return LatLonShape.newLineQuery("shape", relation, line(p[4]));
      case "latLonShape/point":
        return LatLonShape.newPointQuery(
            "shape", relation, new double[][] {{Double.parseDouble(p[4]), Double.parseDouble(p[5])}});
      case "latLonShape/distance":
        return LatLonShape.newDistanceQuery(
            "shape",
            relation,
            new Circle(Double.parseDouble(p[4]), Double.parseDouble(p[5]), Double.parseDouble(p[6])));
      case "xyShape/box":
        return XYShape.newBoxQuery(
            "shape",
            relation,
            Float.parseFloat(p[4]),
            Float.parseFloat(p[5]),
            Float.parseFloat(p[6]),
            Float.parseFloat(p[7]));
      case "xyShape/polygon":
        return XYShape.newPolygonQuery(
            "shape", relation, org.apache.lucene.geo.Shapes.xyFromLonLat(p[4]));
      case "xyShape/multipolygon":
        {
          String[] wkts = p[4].split("#");
          XYPolygon[] polygons = new XYPolygon[wkts.length];
          for (int i = 0; i < wkts.length; i++) {
            polygons[i] = org.apache.lucene.geo.Shapes.xyFromLonLat(wkts[i]);
          }
          return XYShape.newPolygonQuery("shape", relation, polygons);
        }
      case "xyShape/line":
        {
          Line geometry = line(p[4]);
          XYLine xy = new XYLine(asFloats(geometry.getLons()), asFloats(geometry.getLats()));
          return XYShape.newLineQuery("shape", relation, xy);
        }
      case "xyShape/point":
        return XYShape.newPointQuery(
            "shape",
            relation,
            new float[][] {{Float.parseFloat(p[4]), Float.parseFloat(p[5])}});
      case "xyShape/distance":
        return XYShape.newDistanceQuery(
            "shape",
            relation,
            new XYCircle(
                Float.parseFloat(p[4]), Float.parseFloat(p[5]), Float.parseFloat(p[6])));
      default:
        throw new IllegalArgumentException("unknown query " + p[1] + "/" + p[3]);
    }
  }

  private static ShapeField.QueryRelation relation(String name) {
    switch (name) {
      case "intersects":
        return ShapeField.QueryRelation.INTERSECTS;
      case "within":
        return ShapeField.QueryRelation.WITHIN;
      case "disjoint":
        return ShapeField.QueryRelation.DISJOINT;
      case "contains":
        return ShapeField.QueryRelation.CONTAINS;
      default:
        throw new IllegalArgumentException("unknown relation " + name);
    }
  }

  private static Polygon polygon(String wkt) throws Exception {
    return (Polygon)
        SimpleWKTShapeParser.parseExpectedType(wkt, SimpleWKTShapeParser.ShapeType.POLYGON);
  }

  private static Line line(String wkt) throws Exception {
    return (Line)
        SimpleWKTShapeParser.parseExpectedType(wkt, SimpleWKTShapeParser.ShapeType.LINESTRING);
  }

  private static float[] asFloats(double[] values) {
    float[] result = new float[values.length];
    for (int i = 0; i < values.length; i++) {
      result[i] = (float) values[i];
    }
    return result;
  }
}
