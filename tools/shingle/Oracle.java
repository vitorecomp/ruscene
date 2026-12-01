import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.StringReader;
import org.apache.lucene.analysis.Analyzer;
import org.apache.lucene.analysis.TokenStream;
import org.apache.lucene.analysis.core.SimpleAnalyzer;
import org.apache.lucene.analysis.core.StopFilter;
import org.apache.lucene.analysis.core.WhitespaceAnalyzer;
import org.apache.lucene.analysis.en.EnglishAnalyzer;
import org.apache.lucene.analysis.shingle.ShingleFilter;
import org.apache.lucene.analysis.tokenattributes.CharTermAttribute;
import org.apache.lucene.analysis.tokenattributes.OffsetAttribute;
import org.apache.lucene.analysis.tokenattributes.PositionIncrementAttribute;
import org.apache.lucene.analysis.tokenattributes.PositionLengthAttribute;
import org.apache.lucene.analysis.tokenattributes.TypeAttribute;

/**
 * Runs Lucene's own {@link ShingleFilter} over a script of cases, so its output can be diffed
 * against ruscene's port.
 *
 * <p>Each non-empty input line is a tab-separated header: {@code analyzer, stops, min, max,
 * outputUnigrams, outputUnigramsIfNoShingles, separator, filler, text}. For every case it prints
 * {@code case <index>} followed by one line per output token: {@code term, position, startOffset,
 * endOffset, positionLength, type}.
 */
public class Oracle {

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
      run(
          h[0],
          Boolean.parseBoolean(h[1]),
          Integer.parseInt(h[2]),
          Integer.parseInt(h[3]),
          Boolean.parseBoolean(h[4]),
          Boolean.parseBoolean(h[5]),
          h[6],
          h[7],
          h[8]);
      index++;
    }
  }

  static void run(
      String analyzerName,
      boolean stops,
      int min,
      int max,
      boolean outputUnigrams,
      boolean outputUnigramsIfNoShingles,
      String separator,
      String filler,
      String text)
      throws Exception {
    Analyzer base;
    switch (analyzerName) {
      case "simple":
        base = new SimpleAnalyzer();
        break;
      case "whitespace":
        base = new WhitespaceAnalyzer();
        break;
      default:
        throw new IllegalArgumentException("unknown analyzer " + analyzerName);
    }

    TokenStream stream = base.tokenStream("f", new StringReader(text));
    if (stops) {
      stream = new StopFilter(stream, EnglishAnalyzer.ENGLISH_STOP_WORDS_SET);
    }
    ShingleFilter filter = new ShingleFilter(stream, min, max);
    filter.setOutputUnigrams(outputUnigrams);
    filter.setOutputUnigramsIfNoShingles(outputUnigramsIfNoShingles);
    filter.setTokenSeparator(separator);
    filter.setFillerToken(filler);

    CharTermAttribute term = filter.addAttribute(CharTermAttribute.class);
    OffsetAttribute offset = filter.addAttribute(OffsetAttribute.class);
    PositionIncrementAttribute increment = filter.addAttribute(PositionIncrementAttribute.class);
    PositionLengthAttribute length = filter.addAttribute(PositionLengthAttribute.class);
    TypeAttribute type = filter.addAttribute(TypeAttribute.class);

    filter.reset();
    int position = -1;
    while (filter.incrementToken()) {
      position += increment.getPositionIncrement();
      System.out.println(
          term
              + "\t"
              + position
              + "\t"
              + offset.startOffset()
              + "\t"
              + offset.endOffset()
              + "\t"
              + length.getPositionLength()
              + "\t"
              + type.type());
    }
    filter.end();
    filter.close();
  }
}
