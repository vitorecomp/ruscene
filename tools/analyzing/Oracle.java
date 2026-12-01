// A JVM oracle for ruscene's AnalyzingSuggester.
//
// Reads cases from stdin and prints, for each one, the suggestions Lucene's own
// AnalyzingSuggester returns — so the Rust port can be diffed against it.
//
// A case is a tab-separated header, an entry count, that many entries, and one
// query:
//
//     options \t maxSurfaceForms \t maxGraphExpansions \t preservePosInc \t analyzer \t num
//       \t kind \t maxEdits \t transpositions \t nonFuzzyPrefix \t minFuzzyLength \t unicodeAware
//     entryCount
//     term \t weight            (entryCount times)
//     query
//
// `analyzer` is `simple` or `stop`, and `kind` is `analyzing` or `fuzzy`: the
// latter builds a FuzzySuggester with the remaining header fields. One output line per case:
//
//     count \t weight:key|weight:key|...
//
// where `count` is getCount() and an empty result renders as an empty tail.
// A case whose build or lookup throws prints `count \t ERR` — the count is what
// is known by then.

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Set;
import org.apache.lucene.analysis.Analyzer;
import org.apache.lucene.analysis.core.SimpleAnalyzer;
import org.apache.lucene.analysis.core.StopAnalyzer;
import org.apache.lucene.analysis.en.EnglishAnalyzer;
import org.apache.lucene.search.suggest.InputIterator;
import org.apache.lucene.search.suggest.Lookup;
import org.apache.lucene.search.suggest.analyzing.AnalyzingSuggester;
import org.apache.lucene.search.suggest.analyzing.FuzzySuggester;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.IntsRef;
import org.apache.lucene.util.automaton.Automaton;
import org.apache.lucene.util.automaton.LimitedFiniteStringsIterator;
import org.apache.lucene.analysis.TokenStreamToAutomaton;

public class Oracle {

  /** A fixed list of entries, replayed through the InputIterator cursor API. */
  static final class Entries implements InputIterator {
    private final String[] terms;
    private final long[] weights;
    private int index = -1;

    Entries(String[] terms, long[] weights) {
      this.terms = terms;
      this.weights = weights;
    }

    @Override
    public BytesRef next() throws IOException {
      index++;
      if (index >= terms.length) {
        return null;
      }
      return new BytesRef(terms[index]);
    }

    @Override
    public long weight() {
      return weights[index];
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
  }

  private static Analyzer analyzer(String name) {
    if (name.equals("stop")) {
      return new StopAnalyzer(EnglishAnalyzer.ENGLISH_STOP_WORDS_SET);
    }
    return new SimpleAnalyzer();
  }

  public static void main(String[] args) throws Exception {
    boolean dump = args.length > 0 && args[0].equals("--dump");
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    StringBuilder output = new StringBuilder();
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) {
        continue;
      }
      String[] header = line.split("\t", -1);
      int options = Integer.parseInt(header[0]);
      int maxSurfaceForms = Integer.parseInt(header[1]);
      int maxGraphExpansions = Integer.parseInt(header[2]);
      boolean preservePositionIncrements = header[3].equals("1");
      String analyzerName = header[4];
      int num = Integer.parseInt(header[5]);
      boolean fuzzy = header[6].equals("fuzzy");
      int maxEdits = Integer.parseInt(header[7]);
      boolean transpositions = header[8].equals("1");
      int nonFuzzyPrefix = Integer.parseInt(header[9]);
      int minFuzzyLength = Integer.parseInt(header[10]);
      boolean unicodeAware = header[11].equals("1");

      int count = Integer.parseInt(in.readLine());
      String[] terms = new String[count];
      long[] weights = new long[count];
      for (int i = 0; i < count; i++) {
        String[] entry = in.readLine().split("\t", -1);
        terms[i] = entry[0];
        weights[i] = Long.parseLong(entry[1]);
      }
      String query = in.readLine();
      if (query.equals("@EMPTY@")) {
        query = "";
      }

      long total = 0;
      String rendered = "ERR";
      StringBuilder dumped = new StringBuilder();
      try (Directory dir = new ByteBuffersDirectory()) {
        AnalyzingSuggester suggester;
        if (fuzzy) {
          suggester =
              new FuzzySuggester(
                  dir,
                  "tmp",
                  analyzer(analyzerName),
                  analyzer(analyzerName),
                  options,
                  maxSurfaceForms,
                  maxGraphExpansions,
                  preservePositionIncrements,
                  maxEdits,
                  transpositions,
                  nonFuzzyPrefix,
                  minFuzzyLength,
                  unicodeAware);
        } else {
          suggester =
              new AnalyzingSuggester(
                  dir,
                  "tmp",
                  analyzer(analyzerName),
                  analyzer(analyzerName),
                  options,
                  maxSurfaceForms,
                  maxGraphExpansions,
                  preservePositionIncrements);
        }
        suggester.build(new Entries(terms, weights));
        total = suggester.getCount();

        if (dump) {
          // The analyzer's view of each entry and of the query, straight from
          // Lucene's own private methods, so a divergence can be localized to
          // the analysis rather than the search.
          Method toAutomaton =
              AnalyzingSuggester.class.getDeclaredMethod(
                  "toAutomaton", BytesRef.class, TokenStreamToAutomaton.class);
          toAutomaton.setAccessible(true);
          Method toLookupAutomaton =
              AnalyzingSuggester.class.getDeclaredMethod("toLookupAutomaton", CharSequence.class);
          toLookupAutomaton.setAccessible(true);
          Method getTs2a = AnalyzingSuggester.class.getDeclaredMethod("getTokenStreamToAutomaton");
          getTs2a.setAccessible(true);
          TokenStreamToAutomaton ts2a = (TokenStreamToAutomaton) getTs2a.invoke(suggester);

          for (int i = 0; i < count; i++) {
            Automaton entry =
                (Automaton) toAutomaton.invoke(suggester, new BytesRef(terms[i]), ts2a);
            dumped.append("E:").append(terms[i]).append('=').append(finiteStrings(entry)).append('\n');
          }
          Automaton queryAutomaton = (Automaton) toLookupAutomaton.invoke(suggester, query);
          dumped.append("Q=").append(finiteStrings(queryAutomaton)).append('\n');
        }

        StringBuilder results = new StringBuilder();
        List<Lookup.LookupResult> found = suggester.lookup(query, null, false, num);
        for (Lookup.LookupResult result : new ArrayList<>(found)) {
          if (results.length() > 0) {
            results.append('|');
          }
          results.append(result.value).append(':').append(result.key);
        }
        rendered = results.toString();
      } catch (Exception failure) {
        rendered = "ERR";
      }

      output.append(total).append('\t').append(rendered).append('\n').append(dumped);
    }
    System.out.print(output);
  }

  /** The strings an automaton accepts, as space-joined labels, sorted. */
  static String finiteStrings(Automaton automaton) {
    List<String> strings = new ArrayList<>();
    LimitedFiniteStringsIterator iterator =
        new LimitedFiniteStringsIterator(automaton, 1000);
    for (IntsRef string; (string = iterator.next()) != null; ) {
      StringBuilder labels = new StringBuilder();
      for (int i = 0; i < string.length; i++) {
        if (i > 0) {
          labels.append(' ');
        }
        labels.append(string.ints[string.offset + i]);
      }
      strings.add(labels.toString());
    }
    Collections.sort(strings);
    return String.join(";", strings);
  }
}
