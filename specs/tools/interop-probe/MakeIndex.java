import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.store.*;
import org.apache.lucene.util.BytesRef;
import java.nio.file.Paths;

/**
 * Java side of the interchange probe: writes the probe's 1,000 documents with Lucene 10.6.0.
 *
 * <p>{@code write_index.rs} writes the same documents with ruscene. Keep the two in step.
 *
 * <p>Usage: {@code java MakeIndex <directory> <basic|rich> <cfs|nocfs>}
 */
public class MakeIndex {
  public static void main(String[] a) throws Exception {
    try (Directory dir = FSDirectory.open(Paths.get(a[0]))) {
      IndexWriterConfig cfg = new IndexWriterConfig(new StandardAnalyzer());
      cfg.setUseCompoundFile(a[2].equals("cfs"));
      try (IndexWriter w = new IndexWriter(dir, cfg)) {
        for (int i = 0; i < 1000; i++) {
          Document d = new Document();
          d.add(new TextField("body", "the quick brown fox number " + i + " jumps over lazy dog " + (i % 7), Field.Store.NO));
          d.add(new StringField("tag", "tag" + (i % 5), Field.Store.NO));
          d.add(new StoredField("title", "Post " + i));
          if (!a[1].equals("basic")) {
            d.add(new NumericDocValuesField("n", i));
            d.add(new LongPoint("p", i));
            d.add(new SortedDocValuesField("s", new BytesRef("s" + (i % 13))));
          }
          w.addDocument(d);
        }
        w.commit();
      }
    }
  }
}
