// A JVM oracle for ruscene's TokenStreamToAutomaton.
//
// Reads token scripts from stdin and prints, for each one, the set of strings
// its automaton accepts — so a Rust port can be diffed against the real Lucene
// implementation byte for byte.
//
// A case is a flag line followed by its tokens:
//
//     preserveIncrements \t finalOffsetGapAsHole \t unicodeArcs \t finalOffset \t count
//     term \t positionIncrement \t positionLength \t endOffset     (count times)
//
// `@EMPTY@` stands for an empty term. The `end()` of the stream behaves like a
// real Tokenizer's: it leaves the position increment at 0 and sets the final
// offset to `finalOffset`, which is what Lucene's TokenStreamToAutomaton reads
// after the stream is exhausted.
//
// One output line per case: `count \t strings`, where `strings` is the accepted
// strings sorted, joined with ";", each string's labels joined with a space. An
// empty accepted string renders as an empty element.

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import org.apache.lucene.analysis.TokenStream;
import org.apache.lucene.analysis.TokenStreamToAutomaton;
import org.apache.lucene.analysis.tokenattributes.CharTermAttribute;
import org.apache.lucene.analysis.tokenattributes.OffsetAttribute;
import org.apache.lucene.analysis.tokenattributes.PositionIncrementAttribute;
import org.apache.lucene.analysis.tokenattributes.PositionLengthAttribute;
import org.apache.lucene.util.IntsRef;
import org.apache.lucene.util.automaton.Automaton;
import org.apache.lucene.util.automaton.Operations;
import org.apache.lucene.util.automaton.FiniteStringsIterator;

public class Oracle {

  /** A token stream replaying a fixed script. */
  static final class ScriptStream extends TokenStream {
    private final CharTermAttribute term = addAttribute(CharTermAttribute.class);
    private final PositionIncrementAttribute posInc =
        addAttribute(PositionIncrementAttribute.class);
    private final PositionLengthAttribute posLen = addAttribute(PositionLengthAttribute.class);
    private final OffsetAttribute offset = addAttribute(OffsetAttribute.class);

    private final String[] terms;
    private final int[] increments;
    private final int[] lengths;
    private final int[] endOffsets;
    private final int finalOffset;
    private int index = -1;

    ScriptStream(
        String[] terms, int[] increments, int[] lengths, int[] endOffsets, int finalOffset) {
      this.terms = terms;
      this.increments = increments;
      this.lengths = lengths;
      this.endOffsets = endOffsets;
      this.finalOffset = finalOffset;
    }

    @Override
    public boolean incrementToken() {
      if (++index >= terms.length) {
        return false;
      }
      clearAttributes();
      term.append(terms[index]);
      posInc.setPositionIncrement(increments[index]);
      posLen.setPositionLength(lengths[index]);
      offset.setOffset(0, endOffsets[index]);
      return true;
    }

    @Override
    public void end() {
      offset.setOffset(0, finalOffset);
      posInc.setPositionIncrement(0);
    }
  }

  private static String render(IntsRef string) {
    StringBuilder builder = new StringBuilder();
    for (int i = 0; i < string.length; i++) {
      if (i > 0) {
        builder.append(' ');
      }
      builder.append(string.ints[string.offset + i]);
    }
    return builder.toString();
  }

  public static void main(String[] args) throws Exception {
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    StringBuilder output = new StringBuilder();
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) {
        continue;
      }
      String[] flags = line.split("\t", -1);
      boolean preserve = flags[0].equals("1");
      boolean gapAsHole = flags[1].equals("1");
      boolean unicodeArcs = flags[2].equals("1");
      int finalOffset = Integer.parseInt(flags[3]);
      int count = Integer.parseInt(flags[4]);

      String[] terms = new String[count];
      int[] increments = new int[count];
      int[] lengths = new int[count];
      int[] endOffsets = new int[count];
      for (int i = 0; i < count; i++) {
        String[] fields = in.readLine().split("\t", -1);
        terms[i] = fields[0].equals("@EMPTY@") ? "" : fields[0];
        increments[i] = Integer.parseInt(fields[1]);
        lengths[i] = Integer.parseInt(fields[2]);
        endOffsets[i] = Integer.parseInt(fields[3]);
      }

      TokenStreamToAutomaton builder = new TokenStreamToAutomaton();
      builder.setPreservePositionIncrements(preserve);
      builder.setFinalOffsetGapAsHole(gapAsHole);
      builder.setUnicodeArcs(unicodeArcs);
      Automaton automaton =
          builder.toAutomaton(new ScriptStream(terms, increments, lengths, endOffsets, finalOffset));

      // Compare languages, not graphs: both sides enumerate accepted strings.
      Automaton deterministic = Operations.determinize(automaton, 10_000);
      List<String> strings = new ArrayList<>();
      FiniteStringsIterator iterator = new FiniteStringsIterator(deterministic);
      for (IntsRef string = iterator.next(); string != null; string = iterator.next()) {
        strings.add(render(string));
      }
      Collections.sort(strings);
      output.append(strings.size()).append('\t').append(String.join(";", strings)).append('\n');
    }
    System.out.print(output);
  }
}
