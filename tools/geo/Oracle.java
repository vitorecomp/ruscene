import java.io.BufferedReader;
import java.io.InputStreamReader;

import org.apache.lucene.geo.GeoEncodingUtils;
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

  static double d(String[] p, int index) {
    return Double.parseDouble(p[index]);
  }

  static int n(String[] p, int index) {
    return Integer.parseInt(p[index]);
  }

  static float fl(String[] p, int index) {
    return Float.parseFloat(p[index]);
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
      default:
        return "?";
    }
  }
}
