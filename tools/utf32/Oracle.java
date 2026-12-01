import org.apache.lucene.util.automaton.Automaton;
import org.apache.lucene.util.automaton.Operations;
import org.apache.lucene.util.automaton.RunAutomaton;
import org.apache.lucene.util.automaton.UTF32ToUTF8;
import org.apache.lucene.util.automaton.Transition;

/** Prints which byte strings the UTF-8 form of a code point range accepts. */
public final class Utf32Oracle {
  static Automaton range(int start, int end) {
    Automaton a = new Automaton();
    int accept = a.createState();
    a.setAccept(accept, true);
    a.addTransition(0, accept, start, end);
    a.finishState();
    return a;
  }

  static boolean accepts(Automaton a, int[] labels) {
    RunAutomaton r = new RunAutomaton(a);
    int state = 0;
    for (int label : labels) {
      state = r.step(state, label);
      if (state == -1) return false;
    }
    return r.isAccept(state);
  }

  static void probe(Automaton utf32, int[] labels) {
    Automaton utf8 = new UTF32ToUTF8().convert(utf32);
    utf8 = Operations.determinize(utf8, Operations.DEFAULT_DETERMINIZE_WORK_LIMIT);
    StringBuilder b = new StringBuilder();
    for (int label : labels) {
      if (b.length() > 0) b.append(' ');
      b.append(String.format("%02X", label));
    }
    System.out.println(b + "\t" + (accepts(utf8, labels) ? "ACCEPT" : "reject"));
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
    Automaton utf32 = range(start, end);
    for (int i = 2; i < args.length; i++) {
      probe(utf32, hex(args[i]));
    }
  }
}
