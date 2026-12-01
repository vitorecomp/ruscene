// A JVM oracle for ruscene's AnalyzingInfixSuggester.
//
// Reads cases from stdin and prints, for each one, the suggestions Lucene's own
// AnalyzingInfixSuggester returns — so the Rust port can be diffed against it.
//
// A case is a tab-separated header, an operation count, and that many
// operations:
//
//     analyzer \t minPrefixChars \t allTermsRequired \t highlight
//       \t commitOnBuild \t closeIndexWriterOnBuild
//     opCount
//     op...
//
// `analyzer` is `simple`, `whitespace` or `standard`. One operation per line,
// the first field naming it:
//
//     B \t entryCount     then entryCount lines: text \t weight \t payload \t contexts
//     A \t text \t weight \t payload \t contexts
//     U \t text \t weight \t payload \t contexts
//     R                    (refresh)
//     C                    (commit)
//     G                    (getCount)
//     L \t key \t num \t allTermsRequired \t doHighlight \t ctxSpec
//
// A payload is `-` (null) or lowercase hex. A context list is `-` (null) or
// `;`-joined names. A `ctxSpec` is `-` (none) or `;`-joined `name=occur` with
// occur in `must`, `should`, `mustnot`. Output:
//
//     case <i>
//     count <n>                                  (one per G)
//     L <key> <nfound>                           (one per L, then nfound lines)
//     <weight> \t <key> \t <highlight> \t <payload> \t <contexts>
//
// where highlight is `-` when the result carries none, payload is `null`,
// `empty` or hex, and contexts is `null`, `empty` or a sorted comma-joined
// list. An operation that throws prints `ERR <class>` for that operation.

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import org.apache.lucene.analysis.Analyzer;
import org.apache.lucene.analysis.core.SimpleAnalyzer;
import org.apache.lucene.analysis.core.WhitespaceAnalyzer;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.search.BooleanClause;
import org.apache.lucene.search.suggest.InputIterator;
import org.apache.lucene.search.suggest.Lookup;
import org.apache.lucene.search.suggest.Lookup.LookupResult;
import org.apache.lucene.search.suggest.analyzing.AnalyzingInfixSuggester;
import org.apache.lucene.search.suggest.analyzing.BlendedInfixSuggester;
import org.apache.lucene.store.ByteBuffersDirectory;
import org.apache.lucene.store.Directory;
import org.apache.lucene.util.BytesRef;

public class Oracle {

  /** A fixed list of entries, replayed through the InputIterator cursor API. */
  static final class Entries implements InputIterator {
    private final String[] texts;
    private final long[] weights;
    private final byte[][] payloads;
    private final Set<BytesRef>[] contexts;
    private int index = -1;

    @SuppressWarnings("unchecked")
    Entries(String[] texts, long[] weights, byte[][] payloads, Set<BytesRef>[] contexts) {
      this.texts = texts;
      this.weights = weights;
      this.payloads = payloads;
      this.contexts = contexts;
    }

    @Override
    public BytesRef next() {
      index++;
      if (index >= texts.length) {
        return null;
      }
      return new BytesRef(texts[index]);
    }

    @Override
    public long weight() {
      return weights[index];
    }

    @Override
    public BytesRef payload() {
      return payloads[index] == null ? null : new BytesRef(payloads[index]);
    }

    @Override
    public Set<BytesRef> contexts() {
      return contexts[index];
    }

    @Override
    public boolean hasPayloads() {
      return true;
    }

    @Override
    public boolean hasContexts() {
      return true;
    }
  }

  static Analyzer analyzer(String name) {
    switch (name) {
      case "simple":
        return new SimpleAnalyzer();
      case "whitespace":
        return new WhitespaceAnalyzer();
      case "standard":
        return new StandardAnalyzer();
      default:
        throw new IllegalArgumentException("unknown analyzer " + name);
    }
  }

  static BlendedInfixSuggester.BlenderType blenderType(String name) {
    switch (name) {
      case "linear":
        return BlendedInfixSuggester.BlenderType.POSITION_LINEAR;
      case "reciprocal":
        return BlendedInfixSuggester.BlenderType.POSITION_RECIPROCAL;
      case "exponential":
        return BlendedInfixSuggester.BlenderType.POSITION_EXPONENTIAL_RECIPROCAL;
      case "custom":
        return BlendedInfixSuggester.BlenderType.CUSTOM;
      default:
        throw new IllegalArgumentException("unknown blender " + name);
    }
  }

  static byte[] parsePayload(String field) {
    if (field.equals("-")) {
      return null;
    }
    byte[] bytes = new byte[field.length() / 2];
    for (int i = 0; i < bytes.length; i++) {
      bytes[i] = (byte) Integer.parseInt(field.substring(i * 2, i * 2 + 2), 16);
    }
    return bytes;
  }

  static BytesRef parsePayloadRef(String field) {
    byte[] bytes = parsePayload(field);
    return bytes == null ? null : new BytesRef(bytes);
  }

  static Set<BytesRef> parseContexts(String field) {    if (field.equals("-")) {
      return null;
    }
    Set<BytesRef> contexts = new TreeSet<>();
    if (field.isEmpty()) {
      return contexts;
    }
    for (String name : field.split(";", -1)) {
      contexts.add(new BytesRef(name));
    }
    return contexts;
  }

  static Map<BytesRef, BooleanClause.Occur> parseContextSpec(String field) {
    if (field.equals("-")) {
      return null;
    }
    Map<BytesRef, BooleanClause.Occur> info = new LinkedHashMap<>();
    for (String pair : field.split(";", -1)) {
      int eq = pair.indexOf('=');
      String name = pair.substring(0, eq);
      String occur = pair.substring(eq + 1);
      switch (occur) {
        case "must":
          info.put(new BytesRef(name), BooleanClause.Occur.MUST);
          break;
        case "should":
          info.put(new BytesRef(name), BooleanClause.Occur.SHOULD);
          break;
        case "mustnot":
          info.put(new BytesRef(name), BooleanClause.Occur.MUST_NOT);
          break;
        case "filter":
          info.put(new BytesRef(name), BooleanClause.Occur.FILTER);
          break;
        default:
          throw new IllegalArgumentException("unknown occur " + occur);
      }
    }
    return info;
  }

  static String hex(BytesRef bytes) {
    StringBuilder sb = new StringBuilder();
    for (int i = bytes.offset; i < bytes.offset + bytes.length; i++) {
      sb.append(String.format("%02x", bytes.bytes[i]));
    }
    return sb.toString();
  }

  static String renderPayload(BytesRef payload) {
    if (payload == null) {
      return "null";
    }
    if (payload.length == 0) {
      return "empty";
    }
    return hex(payload);
  }

  static String renderContexts(Set<BytesRef> contexts) {
    if (contexts == null) {
      return "null";
    }
    if (contexts.isEmpty()) {
      return "empty";
    }
    List<String> names = new ArrayList<>();
    for (BytesRef context : contexts) {
      names.add(context.utf8ToString());
    }
    java.util.Collections.sort(names);
    return String.join(",", names);
  }

  static String renderResult(LookupResult result) {
    String highlight = result.highlightKey == null ? "-" : result.highlightKey.toString();
    return result.value
        + "\t"
        + result.key
        + "\t"
        + highlight
        + "\t"
        + renderPayload(result.payload)
        + "\t"
        + renderContexts(result.contexts);
  }

  public static void main(String[] args) throws Exception {
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in));
    StringBuilder out = new StringBuilder();
    int caseIndex = 0;
    while (true) {
      String header = in.readLine();
      if (header == null) {
        break;
      }
      if (header.isEmpty()) {
        continue;
      }
      String[] head = header.split("\t", -1);
      String kind = head[0];
      Analyzer analyzer = analyzer(head[1]);
      int minPrefixChars = Integer.parseInt(head[2]);
      boolean allTermsRequired = Boolean.parseBoolean(head[3]);
      boolean highlight = Boolean.parseBoolean(head[4]);
      boolean commitOnBuild = Boolean.parseBoolean(head[5]);
      boolean closeOnBuild = Boolean.parseBoolean(head[6]);
      String blenderName = head[7];
      int numFactor = Integer.parseInt(head[8]);
      double exponent = Double.parseDouble(head[9]);

      String opCountLine = in.readLine();
      int opCount = Integer.parseInt(opCountLine);

      out.append("case ").append(caseIndex).append('\n');

      Directory dir = new ByteBuffersDirectory();
      AnalyzingInfixSuggester suggester;
      if (kind.equals("blended")) {
        suggester =
            new BlendedInfixSuggester(
                dir,
                analyzer,
                analyzer,
                minPrefixChars,
                blenderType(blenderName),
                numFactor,
                exponent,
                commitOnBuild,
                allTermsRequired,
                highlight);
      } else {
        suggester =
            new AnalyzingInfixSuggester(
                dir,
                analyzer,
                analyzer,
                minPrefixChars,
                commitOnBuild,
                allTermsRequired,
                highlight,
                closeOnBuild);
      }

      int lookupIndex = 0;
      for (int op = 0; op < opCount; op++) {
        String line = in.readLine();
        String[] fields = line.split("\t", -1);
        try {
          switch (fields[0]) {
            case "B": {
              int count = Integer.parseInt(fields[1]);
              String[] texts = new String[count];
              long[] weights = new long[count];
              byte[][] payloads = new byte[count][];
              @SuppressWarnings("unchecked")
              Set<BytesRef>[] contexts = new Set[count];
              for (int i = 0; i < count; i++) {
                String[] entry = in.readLine().split("\t", -1);
                texts[i] = entry[0];
                weights[i] = Long.parseLong(entry[1]);
                payloads[i] = parsePayload(entry[2]);
                contexts[i] = parseContexts(entry[3]);
              }
              suggester.build(new Entries(texts, weights, payloads, contexts));
              break;
            }
            case "A":
              suggester.add(
                  new BytesRef(fields[1]),
                  parseContexts(fields[3]),
                  Long.parseLong(fields[2]),
                  parsePayloadRef(fields[4]));
              break;
            case "U":
              suggester.update(
                  new BytesRef(fields[1]),
                  parseContexts(fields[3]),
                  Long.parseLong(fields[2]),
                  parsePayloadRef(fields[4]));
              break;
            case "R":
              suggester.refresh();
              break;
            case "C":
              suggester.commit();
              break;
            case "G":
              out.append("count ").append(suggester.getCount()).append('\n');
              break;
            case "L": {
              String key = fields[1];
              int num = Integer.parseInt(fields[2]);
              boolean req = Boolean.parseBoolean(fields[3]);
              boolean doHighlight = Boolean.parseBoolean(fields[4]);
              Map<BytesRef, BooleanClause.Occur> info = parseContextSpec(fields[5]);
              List<LookupResult> results = suggester.lookup(key, info, num, req, doHighlight);
              out.append("L ")
                  .append(key)
                  .append(' ')
                  .append(results.size())
                  .append(" #")
                  .append(lookupIndex)
                  .append('\n');
              for (LookupResult result : results) {
                out.append(renderResult(result)).append('\n');
              }
              lookupIndex++;
              break;
            }
            default:
              out.append("ERR unknown-op ").append(fields[0]).append('\n');
          }
        } catch (Exception e) {
          out.append("ERR ").append(e.getClass().getSimpleName()).append('\n');
        }
      }
      try {
        suggester.close();
      } catch (Exception e) {
        // Ignore: the case is already complete.
      }
      dir.close();
      caseIndex++;
    }
    System.out.print(out);
  }
}
