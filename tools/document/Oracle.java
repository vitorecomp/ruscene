/*
 * Diffs ruscene's document-layer shape encoding against Lucene's own.
 *
 * Reads a script of tab-separated cases from stdin and writes one
 * "case => result" line per case, exactly like tools/geo/Oracle.java. The Rust
 * side replays the same script, and java_oracle.sh diffs the two.
 */
import org.apache.lucene.document.LatLonShape;
import org.apache.lucene.document.ShapeField;
import org.apache.lucene.document.XYShape;
import org.apache.lucene.geo.Line;
import org.apache.lucene.geo.Polygon;
import org.apache.lucene.geo.SimpleWKTShapeParser;
import org.apache.lucene.geo.XYLine;
import org.apache.lucene.geo.XYPolygon;
import org.apache.lucene.util.NumericUtils;

public final class Oracle {
  private Oracle() {}

  public static void main(String[] args) throws Exception {
    String line;
    java.io.BufferedReader in =
        new java.io.BufferedReader(new java.io.InputStreamReader(System.in));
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
      case "shapeEncode":
        {
          byte[] bytes =
              org.apache.lucene.document.ShapeBridge.encodeTriangle(
                  Integer.parseInt(p[1]),
                  Integer.parseInt(p[2]),
                  Boolean.parseBoolean(p[3]),
                  Integer.parseInt(p[4]),
                  Integer.parseInt(p[5]),
                  Boolean.parseBoolean(p[6]),
                  Integer.parseInt(p[7]),
                  Integer.parseInt(p[8]),
                  Boolean.parseBoolean(p[9]));
          return dims(bytes);
        }
      case "shapeDecode":
        {
          byte[] bytes = new byte[7 * Integer.BYTES];
          for (int i = 0; i < 7; i++) {
            NumericUtils.intToSortableBytes(Integer.parseInt(p[1 + i]), bytes, i * Integer.BYTES);
          }
          return decoded(org.apache.lucene.document.ShapeBridge.decode(bytes));
        }
      case "latLonPolygon":
        {
          Polygon polygon =
              (Polygon) SimpleWKTShapeParser.parseExpectedType(p[1], SimpleWKTShapeParser.ShapeType.POLYGON);
          return fields(LatLonShape.createIndexableFields("shape", polygon, Boolean.parseBoolean(p[2])));
        }
      case "latLonLine":
        {
          Line geometry =
              (Line)
                  SimpleWKTShapeParser.parseExpectedType(
                      p[1], SimpleWKTShapeParser.ShapeType.LINESTRING);
          return fields(LatLonShape.createIndexableFields("shape", geometry));
        }
      case "latLonPoint":
        {
          return fields(
              LatLonShape.createIndexableFields(
                  "shape", Double.parseDouble(p[1]), Double.parseDouble(p[2])));
        }
      case "xyPolygon":
        {
          XYPolygon polygon = org.apache.lucene.geo.Shapes.xyFromLonLat(p[1]);
          return fields(XYShape.createIndexableFields("shape", polygon, Boolean.parseBoolean(p[2])));
        }
      case "xyLine":
        {
          Line geometry =
              (Line)
                  SimpleWKTShapeParser.parseExpectedType(
                      p[1], SimpleWKTShapeParser.ShapeType.LINESTRING);
          XYLine line = new XYLine(asFloats(geometry.getLons()), asFloats(geometry.getLats()));
          return fields(XYShape.createIndexableFields("shape", line));
        }
      case "xyPoint":
        {
          return fields(
              XYShape.createIndexableFields(
                  "shape", Float.parseFloat(p[1]), Float.parseFloat(p[2])));
        }
      default:
        throw new IllegalArgumentException("unknown command " + p[0]);
    }
  }


  /** The seven stored integers of an encoded triangle, joined by commas. */
  private static String dims(byte[] bytes) {
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < 7; i++) {
      if (i > 0) {
        sb.append(',');
      }
      sb.append(NumericUtils.sortableBytesToInt(bytes, i * Integer.BYTES));
    }
    return sb.toString();
  }

  /** The decoded vertices, edge flags and resolved type of an encoded triangle. */
  private static String decoded(ShapeField.DecodedTriangle t) {
    return t.aX
        + ","
        + t.aY
        + ","
        + (t.ab ? 1 : 0)
        + ","
        + t.bX
        + ","
        + t.bY
        + ","
        + (t.bc ? 1 : 0)
        + ","
        + t.cX
        + ","
        + t.cY
        + ","
        + (t.ca ? 1 : 0)
        + ","
        + t.type;
  }

  /** Every indexable field's stored dimensions, joined by `|`. */
  private static String fields(org.apache.lucene.document.Field[] fields) {
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < fields.length; i++) {
      if (i > 0) {
        sb.append('|');
      }
      sb.append(dims(org.apache.lucene.document.ShapeBridge.encodedTriangle(fields[i])));
    }
    return sb.toString();
  }

  private static float[] asFloats(double[] values) {
    float[] result = new float[values.length];
    for (int i = 0; i < values.length; i++) {
      result[i] = (float) values[i];
    }
    return result;
  }
}
