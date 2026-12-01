import org.apache.lucene.util.automaton.Automaton;
import org.apache.lucene.util.automaton.CharacterRunAutomaton;
import org.apache.lucene.util.automaton.Operations;
import org.apache.lucene.util.automaton.UTF32ToUTF8;

/** Dumps a code point range's UTF-8 automaton and probes byte sequences. */
public final class Utf32Oracle {
  static Automaton range(int start, int end) {
    Automaton a = new Automaton();
    int accept = a.createState();
    a.setAccept(accept, true);
    a.addTransition(0, accept, start, end);
    a.finishState();
    return a;
  }

  static Automaton converted(int start, int end) {
    Automaton utf8 = new UTF32ToUTF8().convert(range(start, end));
    return Operations.determinize(utf8, Operations.DEFAULT_DETERMINIZE_WORK_LIMIT);
  }

  static boolean accepts(Automaton a, int[] labels) {
    CharacterRunAutomaton r = new CharacterRunAutomaton(a);
    char[] chars = new char[labels.length];
    for (int i = 0; i < labels.length; i++) chars[i] = (char) labels[i];
    return r.run(chars, 0, chars.length);
  }

  static int[] hex(String s) {
    String[] parts = s.split(" ");
    int[] out = new int[parts.length];
    for (int i = 0; i < parts.length; i++) out[i] = Integer.parseInt(parts[i], 16);
    return out;
  }

  public static void main(String[] args) {
    int start = Integer.parseInt(args[0]);
    int end = Integer.parseInt(args[1]);
    Automaton utf8 = converted(start, end);
    for (int i = 2; i < args.length; i++) {
      int[] labels = hex(args[i]);
      StringBuilder b = new StringBuilder();
      for (int label : labels) {
        if (b.length() > 0) b.append(' ');
        b.append(String.format("%02X", label));
      }
      System.out.println(b + "\t" + (accepts(utf8, labels) ? "ACCEPT" : "reject"));
    }
  }
}
