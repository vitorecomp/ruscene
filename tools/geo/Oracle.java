import java.io.BufferedReader;
import java.io.InputStreamReader;

import org.apache.lucene.geo.Component2D;
import org.apache.lucene.geo.GeoEncodingUtils;
import org.apache.lucene.geo.Line;
import org.apache.lucene.geo.Polygon;
import org.apache.lucene.geo.GeoUtils;
import org.apache.lucene.geo.Rectangle;
import org.apache.lucene.geo.XYEncodingUtils;
import org.apache.lucene.index.PointValues.Relation;
import org.apache.lucene.util.SloppyMath;

/**
 * Reads the shared geo script on stdin and prints, for each case, the answer
 * Lucene itself produces.
 *
 * Each line is {@code <command>\t<args...>}; the output is the same line
 * followed by {@code => <tagged result>}, where a float is tagged {@code f:}
 * and printed as the raw bits in hex, an int is tagged {@code i:} and printed
 * in decimal, and a boolean is tagged {@code b:}. Printing floats as bits
 * avoids any formatting difference between Java and Rust.
 */
public class Oracle {
  public static void main(String[] args) throws Exception {
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    StringBuilder out = new StringBuilder();
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) {
        continue;
      }
      String[] p = line.split("\t", -1);
      String result;
      try {
        result = run(p);
      } catch (RuntimeException e) {
        result = "<error>";
      }
      out.append(line).append(" => ").append(result).append('\n');
    }
    System.out.print(out);
  }

  /** Formats a float result as its raw bits. */
  static String f(double value) {
    return "f:" + Long.toHexString(Double.doubleToRawLongBits(value));
  }

  /** Formats an int result. */
  static String i(long value) {
    return "i:" + value;
  }

  /** Formats a boolean result. */
  static String b(boolean value) {
    return "b:" + value;
  }

  /** Formats a relation result by its name. */
  static String r(Relation relation) {
    return "r:" + relation.name();
  }

  /** Formats a within relation result by its name. */
  static String w(Component2D.WithinRelation relation) {
    return "w:" + relation.name();
  }

  static double d(String[] p, int index) {
    return Double.parseDouble(p[index]);
  }

  static int n(String[] p, int index) {
    return Integer.parseInt(p[index]);
  }

  static float fl(String[] p, int index) {
    return Float.parseFloat(p[index]);
  }

  static boolean bool(String[] p, int index) {
    return Boolean.parseBoolean(p[index]);
  }

  /** Formats a bounding box as four raw-bit floats. */
  static String bounds(Component2D c) {
    return f(c.getMinX()) + "," + f(c.getMaxX()) + "," + f(c.getMinY()) + "," + f(c.getMaxY());
  }

  /** Formats a double as its raw bits, matching the Rust oracle. */
  static String hx(double value) {
    return Long.toHexString(Double.doubleToRawLongBits(value));
  }

  static String join(String[] values) {
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < values.length; i++) {
      if (i > 0) sb.append(',');
      sb.append(values[i]);
    }
    return sb.toString();
  }

  static String bits(double[] values) {
    String[] parts = new String[values.length];
    for (int i = 0; i < values.length; i++) {
      parts[i] = hx(values[i]);
    }
    return join(parts);
  }

  /** Renders a tessellation as a canonical string. */
  static String triangleDump(java.util.List<org.apache.lucene.geo.Tessellator.Triangle> triangles) {
    StringBuilder sb = new StringBuilder();
    for (int i = 0; i < triangles.size(); i++) {
      if (i > 0) sb.append('|');
      sb.append(triangleRow(triangles.get(i)));
    }
    return sb.toString();
  }

  /** Renders one triangle as its three encoded vertices and edge flags. */
  static String triangleRow(org.apache.lucene.geo.Tessellator.Triangle t) {
    StringBuilder sb = new StringBuilder();
    for (int v = 0; v < 3; v++) {
      if (v > 0) sb.append(';');
      sb.append(t.getEncodedX(v))
          .append(',')
          .append(t.getEncodedY(v))
          .append(',')
          .append(t.isEdgefromPolygon(v) ? 1 : 0);
    }
    return sb.toString();
  }

  /** Renders a parsed WKT shape in a form both sides can compare. */
  static String wktDump(Object shape) {
    if (shape == null) {
      return "empty";
    }
    if (shape instanceof double[]) {
      double[] point = (double[]) shape;
      return "pt:" + hx(point[0]) + "," + hx(point[1]);
    }
    if (shape instanceof double[][]) {
      double[][] points = (double[][]) shape;
      StringBuilder sb = new StringBuilder("mpt:");
      for (int i = 0; i < points.length; i++) {
        if (i > 0) sb.append(';');
        sb.append(hx(points[i][0])).append(',').append(hx(points[i][1]));
      }
      return sb.toString();
    }
    if (shape instanceof Line) {
      Line line = (Line) shape;
      return "line:" + bits(line.getLons()) + "|" + bits(line.getLats());
    }
    if (shape instanceof Line[]) {
      Line[] lines = (Line[]) shape;
      StringBuilder sb = new StringBuilder("mls:");
      for (int i = 0; i < lines.length; i++) {
        if (i > 0) sb.append(';');
        sb.append("line:").append(bits(lines[i].getLons())).append('|').append(bits(lines[i].getLats()));
      }
      return sb.toString();
    }
    if (shape instanceof Polygon) {
      return polygonDump((Polygon) shape);
    }
    if (shape instanceof Polygon[]) {
      Polygon[] polygons = (Polygon[]) shape;
      StringBuilder sb = new StringBuilder("mpoly:");
      for (int i = 0; i < polygons.length; i++) {
        if (i > 0) sb.append(';');
        sb.append(polygonDump(polygons[i]));
      }
      return sb.toString();
    }
    if (shape instanceof org.apache.lucene.geo.Rectangle) {
      org.apache.lucene.geo.Rectangle box = (org.apache.lucene.geo.Rectangle) shape;
      return "rect:"
          + hx(box.minLat)
          + ","
          + hx(box.maxLat)
          + ","
          + hx(box.minLon)
          + ","
          + hx(box.maxLon);
    }
    if (shape instanceof Object[]) {
      Object[] shapes = (Object[]) shape;
      StringBuilder sb = new StringBuilder("gc:");
      for (int i = 0; i < shapes.length; i++) {
        if (i > 0) sb.append(';');
        sb.append(wktDump(shapes[i]));
      }
      return sb.toString();
    }
    return "?";
  }

  static String polygonDump(org.apache.lucene.geo.Polygon polygon) {
    StringBuilder sb = new StringBuilder("poly:");
    sb.append(bits(polygon.getPolyLons())).append('|').append(bits(polygon.getPolyLats()));
    org.apache.lucene.geo.Polygon[] holes = polygon.getHoles();
    if (holes != null && holes.length > 0) {
      sb.append('[');
      for (int i = 0; i < holes.length; i++) {
        if (i > 0) sb.append(';');
        sb.append(bits(holes[i].getPolyLons())).append('|').append(bits(holes[i].getPolyLats()));
      }
      sb.append(']');
    }
    return sb.toString();
  }

  static String run(String[] p) {
    switch (p[0]) {
      case "haversinSortKey":
        return f(SloppyMath.haversinSortKey(d(p, 1), d(p, 2), d(p, 3), d(p, 4)));
      case "haversinMeters":
        return f(SloppyMath.haversinMeters(d(p, 1), d(p, 2), d(p, 3), d(p, 4)));
      case "haversinMetersFromKey":
        return f(SloppyMath.haversinMeters(d(p, 1)));
      case "cos":
        return f(SloppyMath.cos(d(p, 1)));
      case "asin":
        return f(SloppyMath.asin(d(p, 1)));
      case "sin":
        return f(SloppyMath.sin(d(p, 1)));
      case "distanceQuerySortKey":
        return f(GeoUtils.distanceQuerySortKey(d(p, 1)));
      case "encodeLat":
        return i(GeoEncodingUtils.encodeLatitude(d(p, 1)));
      case "encodeLatCeil":
        return i(GeoEncodingUtils.encodeLatitudeCeil(d(p, 1)));
      case "encodeLon":
        return i(GeoEncodingUtils.encodeLongitude(d(p, 1)));
      case "encodeLonCeil":
        return i(GeoEncodingUtils.encodeLongitudeCeil(d(p, 1)));
      case "decodeLat":
        return f(GeoEncodingUtils.decodeLatitude(n(p, 1)));
      case "decodeLon":
        return f(GeoEncodingUtils.decodeLongitude(n(p, 1)));
      case "minLonEncoded":
        return i(GeoEncodingUtils.MIN_LON_ENCODED);
      case "maxLonEncoded":
        return i(GeoEncodingUtils.MAX_LON_ENCODED);
      case "xyEncode":
        return i(XYEncodingUtils.encode(fl(p, 1)));
      case "xyDecode":
        return f(XYEncodingUtils.decode(n(p, 1)));
      case "orient":
        return i(GeoUtils.orient(d(p, 1), d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6)));
      case "lineCrosses":
        return b(
            GeoUtils.lineCrossesLine(
                d(p, 1), d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8)));
      case "lineCrossesBoundary":
        return b(
            GeoUtils.lineCrossesLineWithBoundary(
                d(p, 1), d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8)));
      case "lineOverlap":
        return b(
            GeoUtils.lineOverlapLine(
                d(p, 1), d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8)));
      case "relate":
        return r(
            GeoUtils.relate(
                d(p, 1), d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8)));
      case "axisLat":
        return f(Rectangle.axisLat(d(p, 1), d(p, 2)));
      case "axisLatError":
        return f(Rectangle.AXISLAT_ERROR);
      case "rectFromPointDistance": {
        Rectangle box = Rectangle.fromPointDistance(d(p, 1), d(p, 2), d(p, 3));
        return f(box.minLat) + "," + f(box.maxLat) + "," + f(box.minLon) + "," + f(box.maxLon);
      }
      case "distPredTest": {
        GeoEncodingUtils.DistancePredicate predicate =
            GeoEncodingUtils.createDistancePredicate(d(p, 1), d(p, 2), d(p, 3));
        return b(predicate.test(n(p, 4), n(p, 5)));
      }
      case "c2dBounds":
        return bounds(org.apache.lucene.geo.Shapes.build(p[1]));
      case "wktParse": {
        try {
          return wktDump(org.apache.lucene.geo.SimpleWKTShapeParser.parse(p[1]));
        } catch (Exception e) {
          return "<error>";
        }
      }
      case "geojsonParse": {
        try {
          return wktDump(org.apache.lucene.geo.Shapes.parseGeoJson(p[1]));
        } catch (Exception e) {
          return "<error>";
        }
      }
      case "tessellate": {
        try {
          return triangleDump(
              org.apache.lucene.geo.Shapes.tessellateWkt(p[1], Boolean.parseBoolean(p[2])));
        } catch (Exception e) {
          return "<error>";
        }
      }
      case "tessellateMulti": {
        try {
          return triangleDump(
              org.apache.lucene.geo.Shapes.tessellateMultiWkt(p[1], Boolean.parseBoolean(p[2])));
        } catch (Exception e) {
          return "<error>";
        }
      }
      case "tessellateXy": {
        try {
          return triangleDump(
              org.apache.lucene.geo.Shapes.tessellateXyWkt(p[1], Boolean.parseBoolean(p[2])));
        } catch (Exception e) {
          return "<error>";
        }
      }
      case "c2dPredTest": {
        org.apache.lucene.geo.GeoEncodingUtils.Component2DPredicate predicate =
            org.apache.lucene.geo.GeoEncodingUtils.createComponentPredicate(
                org.apache.lucene.geo.Shapes.build(p[1]));
        return b(predicate.test(n(p, 2), n(p, 3)));
      }
      case "c2dContains":
        return b(org.apache.lucene.geo.Shapes.build(p[1]).contains(d(p, 2), d(p, 3)));
      case "c2dRelate":
        return r(
            org.apache.lucene.geo.Shapes.build(p[1]).relate(d(p, 2), d(p, 3), d(p, 4), d(p, 5)));
      case "c2dIntersectsLine":
        return b(
            org.apache.lucene.geo.Shapes.build(p[1])
                .intersectsLine(d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8), d(p, 9)));
      case "c2dContainsLine":
        return b(
            org.apache.lucene.geo.Shapes.build(p[1])
                .containsLine(d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8), d(p, 9)));
      case "c2dIntersectsTriangle":
        return b(
            org.apache.lucene.geo.Shapes.build(p[1])
                .intersectsTriangle(
                    d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8), d(p, 9), d(p, 10),
                    d(p, 11)));
      case "c2dContainsTriangle":
        return b(
            org.apache.lucene.geo.Shapes.build(p[1])
                .containsTriangle(
                    d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), d(p, 8), d(p, 9), d(p, 10),
                    d(p, 11)));
      case "c2dWithinPoint":
        return w(org.apache.lucene.geo.Shapes.build(p[1]).withinPoint(d(p, 2), d(p, 3)));
      case "c2dWithinLine":
        return w(
            org.apache.lucene.geo.Shapes.build(p[1])
                .withinLine(
                    d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), bool(p, 8), d(p, 9), d(p, 10)));
      case "c2dWithinTriangle":
        return w(
            org.apache.lucene.geo.Shapes.build(p[1])
                .withinTriangle(
                    d(p, 2), d(p, 3), d(p, 4), d(p, 5), d(p, 6), d(p, 7), bool(p, 8), d(p, 9),
                    d(p, 10), bool(p, 11), d(p, 12), d(p, 13), bool(p, 14)));
      default:
        return "?";
    }
  }
}
