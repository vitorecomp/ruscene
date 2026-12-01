import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.search.spell.Dictionary;
import org.apache.lucene.search.spell.SpellChecker;
import org.apache.lucene.search.suggest.InputIterator;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.BytesRefIterator;

/**
 * Reads the shared SpellChecker script on stdin and prints, for each case,
 * the suggestions Lucene itself produces.
 *
 * Each line is: {@code <accuracy> <numSug> <word>\t<space-separated words>}.
 * Output is: {@code <word> => <comma-separated suggestions>}.
 */
public class Oracle {
  public static void main(String[] args) throws Exception {
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    StringBuilder out = new StringBuilder();
    String line;
    while ((line = in.readLine()) != null) {
      line = line.trim();
      if (line.isEmpty()) {
        continue;
      }
      String[] halves = line.split("\t", -1);
      String[] head = halves[0].split(" ", -1);
      float accuracy = Float.parseFloat(head[0]);
      int numSug = Integer.parseInt(head[1]);
      String word = head[2];
      List<String> words = new ArrayList<>();
      if (halves.length > 1 && !halves[1].isEmpty()) {
        words.addAll(Arrays.asList(halves[1].split(" ")));
      }

      Directory dir = new ByteBuffersDirectory();
      SpellChecker checker = new SpellChecker(dir);
      checker.indexDictionary(new ListDictionary(words), new IndexWriterConfig(null), true);
      String[] suggestions = checker.suggestSimilar(word, numSug, accuracy);
      out.append(word).append(" => ").append(String.join(",", suggestions)).append('\n');
      checker.close();
    }
    System.out.print(out);
  }

  /** A dictionary over a fixed list of words, weighed one each. */
  static class ListDictionary implements Dictionary {
    private final List<String> words;

    ListDictionary(List<String> words) {
      this.words = words;
    }

    @Override
    public InputIterator getEntryIterator() {
      final List<BytesRef> refs = new ArrayList<>();
      for (String word : words) {
        refs.add(new BytesRef(word));
      }
      return new InputIterator.InputIteratorWrapper(
          new BytesRefIterator() {
            private int index = 0;

            @Override
            public BytesRef next() {
              return index < refs.size() ? refs.get(index++) : null;
            }
          });
    }
  }
}
