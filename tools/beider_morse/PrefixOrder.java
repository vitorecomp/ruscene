import java.util.*;

/**
 * Prints the order Commons Codec's {@code PhoneticEngine.NAME_PREFIXES}
 * {@code HashSet}s iterate in.
 *
 * The generic name-prefix scan returns on the first prefix that matches, so the
 * iteration order decides the encoding of names such as "de la Fontaine".
 * ruscene stores the same prefixes as ordered slices, and this program is how
 * those orders were read off the reference implementation.
 *
 * Usage: javac -d /tmp/orderclasses tools/beider_morse/PrefixOrder.java &&
 *        java -cp /tmp/orderclasses PrefixOrder
 */
public class PrefixOrder {
  public static void main(String[] args) {
    Set<String> generic =
        Collections.unmodifiableSet(
            new HashSet<>(
                Arrays.asList(
                    "da", "dal", "de", "del", "dela", "de la", "della", "des", "di", "do", "dos",
                    "du", "van", "von")));
    Set<String> ash =
        Collections.unmodifiableSet(
            new HashSet<>(Arrays.asList("bar", "ben", "da", "de", "van", "von")));
    Set<String> sep =
        Collections.unmodifiableSet(
            new HashSet<>(
                Arrays.asList(
                    "al", "el", "da", "dal", "de", "del", "dela", "de la", "della", "des", "di",
                    "do", "dos", "du", "van", "von")));
    System.out.println("generic=" + new ArrayList<>(generic));
    System.out.println("ash=" + new ArrayList<>(ash));
    System.out.println("sep=" + new ArrayList<>(sep));
  }
}
