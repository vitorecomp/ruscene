import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.store.*;
import org.apache.lucene.util.BytesRef;
import java.nio.file.Paths;

/**
 * Writes one index that exercises every file of the default codec of Lucene 10.6.0, including a
 * deletion. The file inventory in {@code specs/05-formats.md} was read from its output.
 *
 * <p>Usage: {@code java FullIndex <directory> <cfs|nocfs>}
 */
public class FullIndex {
  public static void main(String[] a) throws Exception {
    try (Directory dir = FSDirectory.open(Paths.get(a[0]))) {
      IndexWriterConfig cfg = new IndexWriterConfig(new StandardAnalyzer());
      cfg.setUseCompoundFile(a[1].equals("cfs"));
      cfg.setMergePolicy(NoMergePolicy.INSTANCE);
      FieldType tv = new FieldType(TextField.TYPE_NOT_STORED);
      tv.setStoreTermVectors(true);
      tv.setStoreTermVectorPositions(true);
      tv.setStoreTermVectorOffsets(true);
      tv.setIndexOptions(IndexOptions.DOCS_AND_FREQS_AND_POSITIONS_AND_OFFSETS);
      tv.freeze();
      try (IndexWriter w = new IndexWriter(dir, cfg)) {
        for (int i = 0; i < 2000; i++) {
          Document d = new Document();
          d.add(new StringField("id", "doc" + i, Field.Store.YES));
          d.add(new Field("body", "the quick brown fox number " + i + " jumps over lazy dog " + (i % 7), tv));
          d.add(new NumericDocValuesField("n", i));
          d.add(new SortedDocValuesField("s", new BytesRef("s" + (i % 13))));
          d.add(new SortedSetDocValuesField("ss", new BytesRef("t" + (i % 3))));
          d.add(new SortedNumericDocValuesField("sn", i % 11));
          d.add(new BinaryDocValuesField("b", new BytesRef("bin" + i)));
          d.add(new LongPoint("p", i));
          d.add(new LatLonPoint("geo", (i % 90), (i % 180)));
          d.add(new KnnFloatVectorField("v", new float[] {i % 5, i % 7, i % 3, 1f}));
          w.addDocument(d);
        }
        w.commit();
        w.deleteDocuments(new Term("id", "doc7"));
        w.commit();
      }
    }
  }
}
