package org.apache.lucene.analysis;

import java.util.HashMap;

/**
 * A minimal stand-in for Lucene's {@code CharArrayMap}, providing only the
 * methods {@code KStemmer} actually calls. The real class pulls in the rest of
 * Lucene's core, which the oracle does not otherwise need; this stub keeps the
 * oracle build self-contained while preserving KStemmer's lookup behaviour
 * (a plain string-keyed map, matching Lucene's case-sensitive map).
 */
public class CharArrayMap<V> {
  private final HashMap<String, V> map;

  public CharArrayMap(int startSize, boolean ignoreCase) {
    map = new HashMap<>(startSize);
  }

  public boolean containsKey(String key) {
    return map.containsKey(key);
  }

  public void put(String key, V value) {
    map.put(key, value);
  }

  public V get(char[] text, int offset, int length) {
    return map.get(new String(text, offset, length));
  }
}
