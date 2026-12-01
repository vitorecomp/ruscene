package org.apache.lucene.geo;

import java.text.ParseException;

/**
 * Builds {@link Component2D} shapes from the compact spec the oracle script uses.
 *
 * The classes in this package are package-private, so the oracle — which lives in
 * the default package — needs a bridge. The spec grammar is:
 *
 * <ul>
 *   <li>{@code point:lat,lon}
 *   <li>{@code xyPoint:x,y}
 *   <li>{@code rect:minLat,maxLat,minLon,maxLon}
 *   <li>{@code xyRect:minX,maxX,minY,maxY}
 *   <li>{@code line:lat,lon,lat,lon,...}
 *   <li>{@code xyLine:x,y,x,y,...}
 *   <li>{@code poly:lat,lon,...|lat,lon,...} — the first segment is the shell and
 *       the rest are holes
 *   <li>{@code xyPoly:x,y,...|x,y,...}
 *   <li>{@code tree:shape;shape;...} — combined through {@link ComponentTree}
 * </ul>
 */
public final class Shapes {
  private Shapes() {}

  /** Builds the component the spec describes. */
  public static Component2D build(String spec) {
    if (spec.startsWith("tree:")) {
      String[] parts = spec.substring("tree:".length()).split(";", -1);
      Component2D[] components = new Component2D[parts.length];
      for (int i = 0; i < parts.length; i++) {
        components[i] = build(parts[i]);
      }
      return ComponentTree.create(components);
    }

    int colon = spec.indexOf(':');
    if (colon < 0) {
      throw new IllegalArgumentException("missing ':' in shape spec: " + spec);
    }
    String kind = spec.substring(0, colon);
    String rest = spec.substring(colon + 1);

    switch (kind) {
      case "point": {
        double[] v = doubles(rest);
        return Point2D.create(new Point(v[0], v[1]));
      }
      case "xyPoint": {
        float[] v = floats(rest);
        return Point2D.create(new XYPoint(v[0], v[1]));
      }
      case "rect": {
        double[] v = doubles(rest);
        return Rectangle2D.create(new Rectangle(v[0], v[1], v[2], v[3]));
      }
      case "xyRect": {
        float[] v = floats(rest);
        return Rectangle2D.create(new XYRectangle(v[0], v[1], v[2], v[3]));
      }
      case "line": {
        double[] v = doubles(rest);
        return Line2D.create(new Line(evens(v), odds(v)));
      }
      case "xyLine": {
        float[] v = floats(rest);
        return Line2D.create(new XYLine(evens(v), odds(v)));
      }
      case "poly":
        return Polygon2D.create(latLonPolygon(rest));
      case "xyPoly":
        return Polygon2D.create(xyPolygon(rest));
      case "circle": {
        double[] v = doubles(rest);
        return Circle2D.create(new Circle(v[0], v[1], v[2]));
      }
      case "xyCircle": {
        float[] v = floats(rest);
        return Circle2D.create(new XYCircle(v[0], v[1], v[2]));
      }
      default:
        throw new IllegalArgumentException("unknown shape kind: " + kind);
    }
  }

  private static Polygon latLonPolygon(String rest) {
    String[] segments = rest.split("\\|", -1);
    Polygon[] holes = new Polygon[segments.length - 1];
    for (int i = 1; i < segments.length; i++) {
      double[] v = doubles(segments[i]);
      holes[i - 1] = new Polygon(evens(v), odds(v));
    }
    double[] shell = doubles(segments[0]);
    return new Polygon(evens(shell), odds(shell), holes);
  }

  private static XYPolygon xyPolygon(String rest) {
    String[] segments = rest.split("\\|", -1);
    XYPolygon[] holes = new XYPolygon[segments.length - 1];
    for (int i = 1; i < segments.length; i++) {
      float[] v = floats(segments[i]);
      holes[i - 1] = new XYPolygon(evens(v), odds(v));
    }
    float[] shell = floats(segments[0]);
    return new XYPolygon(evens(shell), odds(shell), holes);
  }

  private static double[] doubles(String list) {
    String[] parts = list.split(",", -1);
    double[] values = new double[parts.length];
    for (int i = 0; i < parts.length; i++) {
      values[i] = Double.parseDouble(parts[i]);
    }
    return values;
  }

  private static float[] floats(String list) {
    String[] parts = list.split(",", -1);
    float[] values = new float[parts.length];
    for (int i = 0; i < parts.length; i++) {
      values[i] = Float.parseFloat(parts[i]);
    }
    return values;
  }

  private static double[] evens(double[] values) {
    double[] result = new double[values.length / 2];
    for (int i = 0; i < result.length; i++) {
      result[i] = values[2 * i];
    }
    return result;
  }

  private static double[] odds(double[] values) {
    double[] result = new double[values.length / 2];
    for (int i = 0; i < result.length; i++) {
      result[i] = values[2 * i + 1];
    }
    return result;
  }

  private static float[] evens(float[] values) {
    float[] result = new float[values.length / 2];
    for (int i = 0; i < result.length; i++) {
      result[i] = values[2 * i];
    }
    return result;
  }

  private static float[] odds(float[] values) {
    float[] result = new float[values.length / 2];
    for (int i = 0; i < result.length; i++) {
      result[i] = values[2 * i + 1];
    }
    return result;
  }

  /** Parses a GeoJSON object into polygons, for the oracle. */
  public static Polygon[] parseGeoJson(String input) throws java.io.IOException, ParseException {
    return new SimpleGeoJSONPolygonParser(input).parse();
  }

  /** Parses a WKT polygon and tessellates it, for the oracle. */
  public static java.util.List<Tessellator.Triangle> tessellateWkt(String wkt, boolean check)
      throws java.io.IOException, ParseException {
    Polygon polygon = (Polygon) SimpleWKTShapeParser.parseExpectedType(wkt, SimpleWKTShapeParser.ShapeType.POLYGON);
    return Tessellator.tessellate(polygon, check);
  }

  /** Parses a WKT multipolygon and tessellates each part, for the oracle. */
  public static java.util.List<Tessellator.Triangle> tessellateMultiWkt(String wkt, boolean check)
      throws java.io.IOException, ParseException {
    Polygon[] polygons =
        (Polygon[]) SimpleWKTShapeParser.parseExpectedType(wkt, SimpleWKTShapeParser.ShapeType.MULTIPOLYGON);
    java.util.List<Tessellator.Triangle> result = new java.util.ArrayList<>();
    for (Polygon polygon : polygons) {
      result.addAll(Tessellator.tessellate(polygon, check));
    }
    return result;
  }

  /** Parses a WKT polygon and tessellates it as cartesian, for the oracle. */
  public static java.util.List<Tessellator.Triangle> tessellateXyWkt(String wkt, boolean check)
      throws java.io.IOException, ParseException {
    XYPolygon polygon = xyFromLonLat(wkt);
    return Tessellator.tessellate(polygon, check);
  }

  /** Reinterprets a WKT polygon's `(lon, lat)` pairs as cartesian `(x, y)`. */
  private static XYPolygon xyFromLonLat(String wkt) throws java.io.IOException, ParseException {
    Polygon polygon = (Polygon) SimpleWKTShapeParser.parseExpectedType(wkt, SimpleWKTShapeParser.ShapeType.POLYGON);
    XYPolygon[] holes = new XYPolygon[polygon.numHoles()];
    for (int i = 0; i < holes.length; i++) {
      holes[i] = xyRingAsRing(polygon.getHole(i));
    }
    return xyRingAsRing(polygon, holes);
  }

  private static XYPolygon xyRingAsRing(Polygon polygon, XYPolygon... holes) {
    double[] lons = polygon.getPolyLons();
    double[] lats = polygon.getPolyLats();
    float[] xs = new float[lons.length];
    float[] ys = new float[lats.length];
    for (int i = 0; i < lons.length; i++) {
      xs[i] = (float) lons[i];
      ys[i] = (float) lats[i];
    }
    return new XYPolygon(xs, ys, holes);
  }
}
