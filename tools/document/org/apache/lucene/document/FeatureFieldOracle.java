/*
 * Diffs ruscene's feature fields against Lucene's own.
 *
 * Reads a script of tab-separated operations from stdin and writes one
 * "line => result" line per line. The Rust side replays the same script, and
 * feature_field_oracle.sh diffs the two.
 *
 * Float arguments travel as the lowercase hex of their IEEE-754 bits so both
 * sides see the same value. A `feature` line adds one feature to the current
 * document (`feature <field> <name> <valuebits>`); a `query` line is answered
 * against every document added so far:
 *
 *   query linear          <field> <name> <weight>
 *   query log             <field> <name> <weight> <scaling>
 *   query saturation      <field> <name> <weight> <pivot>
 *   query saturationauto  <field> <name>
 *   query sigmoid         <field> <name> <weight> <pivot> <exponent>
 *
 * Answers are `doc:scorebits` pairs, comma-joined and ascending by document.
 */
import java.util.ArrayList;
import java.util.List;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.FeatureField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

public final class FeatureFieldOracle {
  private FeatureFieldOracle() {}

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
      case "feature":
        pending.add(new FeatureField(p[1], p[2], bits(p[3])));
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
    flush();
    String name = p[2];
    String feature = p[3];
    Query q;
    switch (p[1]) {
      case "linear":
        q = FeatureField.newLinearQuery(name, feature, bits(p[4]));
        break;
      case "log":
        q = FeatureField.newLogQuery(name, feature, bits(p[4]), bits(p[5]));
        break;
      case "saturation":
        q = FeatureField.newSaturationQuery(name, feature, bits(p[4]), bits(p[5]));
        break;
      case "saturationauto":
        q = FeatureField.newSaturationQuery(name, feature);
        break;
      case "sigmoid":
        q = FeatureField.newSigmoidQuery(name, feature, bits(p[4]), bits(p[5]), bits(p[6]));
        break;
      default:
        throw new IllegalArgumentException("unknown query " + p[1]);
    }

    DirectoryReader reader = DirectoryReader.open(WRITER);
    try {
      IndexSearcher searcher = new IndexSearcher(reader);
      TopDocs top = searcher.search(q, Integer.MAX_VALUE);
      List<ScoreDoc> docs = new ArrayList<>(List.of(top.scoreDocs));
      docs.sort((a, b) -> Integer.compare(a.doc, b.doc));
      StringBuilder sb = new StringBuilder();
      for (int i = 0; i < docs.size(); i++) {
        if (i > 0) {
          sb.append(',');
        }
        ScoreDoc scoreDoc = docs.get(i);
        sb.append(scoreDoc.doc);
        sb.append(':');
        sb.append(String.format("%08x", Float.floatToIntBits(scoreDoc.score)));
      }
      return sb.toString();
    } finally {
      reader.close();
    }
  }

  private static float bits(String hex) {
    return Float.intBitsToFloat(Integer.parseUnsignedInt(hex, 16));
  }
}
