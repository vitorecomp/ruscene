import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.List;

import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.StringField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.spell.CombineSuggestion;
import org.apache.lucene.search.spell.SuggestMode;
import org.apache.lucene.search.spell.SuggestWord;
import org.apache.lucene.search.spell.WordBreakSpellChecker;
import org.apache.lucene.search.spell.WordBreakSpellChecker.BreakSuggestionSortMethod;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;

/**
 * Reads the shared WordBreakSpellChecker script on stdin and prints, for each
 * case, what Lucene itself suggests.
 *
 * Each line is tab-separated: {@code <op>\t<params>\t<payload>\t<dict>}, where
 * {@code op} is {@code B} (word breaks) or {@code C} (word combinations),
 * {@code params} are the numeric/word options, {@code payload} is the term to
 * break or the space-separated terms to combine (with {@code ~} meaning the
 * separator), and {@code dict} is a space-separated list of {@code term:freq}.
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
      String[] parts = line.split("\t", -1);
      String op = parts[0].trim();
      String[] params = parts[1].trim().split(" ");
      String payload = parts[2];
      String config = parts.length > 3 ? parts[3] : "";
      String dictField = parts.length > 4 ? parts[4] : "";

      Directory dir = new ByteBuffersDirectory();
      IndexWriter writer = new IndexWriter(dir, new IndexWriterConfig(null));
      if (!dictField.isEmpty()) {
        for (String entry : dictField.split(" ")) {
          int colon = entry.lastIndexOf(':');
          String term = entry.substring(0, colon);
          int freq = Integer.parseInt(entry.substring(colon + 1));
          for (int i = 0; i < freq; i++) {
            Document doc = new Document();
            doc.add(new StringField("word", term, Field.Store.NO));
            writer.addDocument(doc);
          }
        }
      }
      writer.close();
      DirectoryReader reader = DirectoryReader.open(dir);
      WordBreakSpellChecker checker = new WordBreakSpellChecker();
      if (!config.isEmpty()) {
        String[] cfg = config.split("\\|", -1);
        if (cfg.length > 0 && !cfg[0].equals("-")) {
          checker.setMinSuggestionFrequency(Integer.parseInt(cfg[0]));
        }
        if (cfg.length > 1 && !cfg[1].equals("-")) {
          checker.setMinBreakWordLength(Integer.parseInt(cfg[1]));
        }
        if (cfg.length > 2 && !cfg[2].equals("-")) {
          checker.setMaxChanges(Integer.parseInt(cfg[2]));
        }
        if (cfg.length > 3 && !cfg[3].equals("-")) {
          checker.setMaxCombineWordLength(Integer.parseInt(cfg[3]));
        }
        if (cfg.length > 4 && !cfg[4].equals("-")) {
          checker.setMaxEvaluations(Integer.parseInt(cfg[4]));
        }
      }

      if (op.equals("B")) {
        int maxSug = Integer.parseInt(params[0]);
        SuggestMode mode = mode(params[1]);
        BreakSuggestionSortMethod sort =
            params[2].equals("SUM")
                ? BreakSuggestionSortMethod.NUM_CHANGES_THEN_SUMMED_FREQUENCY
                : BreakSuggestionSortMethod.NUM_CHANGES_THEN_MAX_FREQUENCY;
        SuggestWord[][] result =
            checker.suggestWordBreaks(new Term("word", payload), maxSug, reader, mode, sort);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < result.length; i++) {
          if (i > 0) {
            sb.append('|');
          }
          for (int j = 0; j < result[i].length; j++) {
            if (j > 0) {
              sb.append(',');
            }
            sb.append(result[i][j].string).append(':').append((int) result[i][j].score);
          }
        }
        out.append("B ").append(payload).append(" => ").append(sb).append('\n');
      } else {
        int maxSug = Integer.parseInt(params[0]);
        SuggestMode mode = mode(params[1]);
        String[] raw = payload.isEmpty() ? new String[0] : payload.split(" ");
        Term[] terms = new Term[raw.length];
        for (int i = 0; i < raw.length; i++) {
          terms[i] =
              raw[i].equals("~")
                  ? WordBreakSpellChecker.SEPARATOR_TERM
                  : new Term("word", raw[i]);
        }
        CombineSuggestion[] result = checker.suggestWordCombinations(terms, maxSug, reader, mode);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < result.length; i++) {
          if (i > 0) {
            sb.append('|');
          }
          sb.append(result[i].suggestion().string)
              .append(':')
              .append(result[i].suggestion().freq)
              .append('[');
          int[] indexes = result[i].originalTermIndexes();
          for (int j = 0; j < indexes.length; j++) {
            if (j > 0) {
              sb.append('+');
            }
            sb.append(indexes[j]);
          }
          sb.append(']');
        }
        out.append("C ").append(payload).append(" => ").append(sb).append('\n');
      }
      reader.close();
    }
    System.out.print(out);
  }

  /** Maps a script token to a suggest mode. */
  static SuggestMode mode(String token) {
    switch (token) {
      case "A":
        return SuggestMode.SUGGEST_ALWAYS;
      case "M":
        return SuggestMode.SUGGEST_MORE_POPULAR;
      default:
        return SuggestMode.SUGGEST_WHEN_NOT_IN_INDEX;
    }
  }
}
