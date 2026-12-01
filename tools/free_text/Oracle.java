import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.List;
import java.util.Set;
import org.apache.lucene.analysis.Analyzer;
import org.apache.lucene.analysis.core.SimpleAnalyzer;
import org.apache.lucene.analysis.core.StopAnalyzer;
import org.apache.lucene.analysis.core.WhitespaceAnalyzer;
import org.apache.lucene.analysis.en.EnglishAnalyzer;
import org.apache.lucene.search.suggest.InputIterator;
import org.apache.lucene.search.suggest.Lookup;
import org.apache.lucene.search.suggest.analyzing.FreeTextSuggester;
import org.apache.lucene.util.BytesRef;

/**
 * Runs Lucene's own {@link FreeTextSuggester} over a script of cases, so its output can be diffed
 * against ruscene's port.
 *
 * <p>Each non-empty input line is a tab-separated header: {@code analyzer, grams, separatorHex, num,
 * key, sugg1|sugg2|...}. For every case it prints {@code case <index>} followed by one line per
 * lookup result: {@code value, key} with the separator byte shown as U+241E.
 */
public class Oracle {

  /** The visible stand-in both sides print in place of the separator byte. */
  static final char SEP_PLACEHOLDER = '\u241e';

  public static void main(String[] args) throws Exception {
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
    String header;
    int index = 0;
    while ((header = in.readLine()) != null) {
      if (header.isEmpty()) {
        continue;
      }
      String[] h = header.split("\t", -1);
      System.out.println("case " + index);
      List<String> suggestions = h[5].isEmpty() ? List.of() : List.of(h[5].split("\\|", -1));
      try {
        run(
            h[0],
            Integer.parseInt(h[1]),
            Integer.parseInt(h[2], 16),
            Integer.parseInt(h[3]),
            h[4],
            suggestions);
      } catch (RuntimeException e) {
        // The port is expected to reject the same inputs Lucene rejects.
        System.out.println("error");
      }
      index++;
    }
  }

  static void run(
      String analyzerName, int grams, int separator, int num, String key, List<String> suggestions)
      throws Exception {
    Analyzer analyzer;
    switch (analyzerName) {
      case "simple":
        analyzer = new SimpleAnalyzer();
        break;
      case "stop":
        analyzer = new StopAnalyzer(EnglishAnalyzer.ENGLISH_STOP_WORDS_SET);
        break;
      case "whitespace":
        analyzer = new WhitespaceAnalyzer();
        break;
      default:
        throw new IllegalArgumentException("unknown analyzer " + analyzerName);
    }

    final String[] forms = suggestions.toArray(new String[0]);
    InputIterator iterator =
        new InputIterator() {
          int i = 0;

          @Override
          public BytesRef next() {
            return i < forms.length ? new BytesRef(forms[i++]) : null;
          }

          @Override
          public long weight() {
            return 0;
          }

          @Override
          public BytesRef payload() {
            return null;
          }

          @Override
          public boolean hasPayloads() {
            return false;
          }

          @Override
          public Set<BytesRef> contexts() {
            return null;
          }

          @Override
          public boolean hasContexts() {
            return false;
          }
        };

    FreeTextSuggester suggester =
        new FreeTextSuggester(analyzer, analyzer, grams, (byte) separator);
    suggester.build(iterator);

    for (Lookup.LookupResult result : suggester.lookup(key, num)) {
      String surface = result.key.toString().replace((char) separator, SEP_PLACEHOLDER);
      System.out.println(result.value + "\t" + surface);
    }
  }
}
