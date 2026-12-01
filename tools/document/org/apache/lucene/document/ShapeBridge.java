package org.apache.lucene.document;

import org.apache.lucene.util.BytesRef;

/**
 * Reaches the parts of the shape fields the oracle cannot see from outside the package.
 *
 * {@link Field#fieldsData} and {@link ShapeField.Triangle}'s constructors are package-private, so
 * the oracle — which lives in the default package — needs a bridge to read a shape field's encoded
 * payload and to call the encoder directly.
 */
public final class ShapeBridge {
  private ShapeBridge() {}

  /** The encoded triangle bytes of a {@link ShapeField.Triangle}. */
  public static byte[] encodedTriangle(Field field) {
    return ((BytesRef) field.fieldsData).bytes.clone();
  }

  /** Encodes a triangle exactly as {@link ShapeField#encodeTriangle} does. */
  public static byte[] encodeTriangle(
      int aY, int aX, boolean ab, int bY, int bX, boolean bc, int cY, int cX, boolean ca) {
    byte[] bytes = new byte[7 * Integer.BYTES];
    ShapeField.encodeTriangle(bytes, aY, aX, ab, bY, bX, bc, cY, cX, ca);
    return bytes;
  }

  /** Decodes a triangle written by {@link #encodeTriangle}. */
  public static ShapeField.DecodedTriangle decode(byte[] bytes) {
    ShapeField.DecodedTriangle triangle = new ShapeField.DecodedTriangle();
    ShapeField.decodeTriangle(bytes, triangle);
    return triangle;
  }
}
