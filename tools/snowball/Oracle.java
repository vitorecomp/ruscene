import java.io.BufferedReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import org.tartarus.snowball.SnowballStemmer;

/**
 * Stems every line of the given file with the named {@code org.tartarus.snowball.ext} stemmer and
 * writes the stems to stdout, one per line — the Java side of the parity diff against {@code
 * examples/snowball_stem.rs}.
 *
 * <p>Usage: {@code java Oracle <ClassName> <input-file>}
 */
public class Oracle {
  public static void main(String[] args) throws Exception {
    if (args.length != 2) {
      System.err.println("usage: Oracle <ClassName> <input-file>");
      System.exit(2);
    }
    SnowballStemmer stemmer =
        (SnowballStemmer)
            Class.forName("org.tartarus.snowball.ext." + args[0])
                .getDeclaredConstructor()
                .newInstance();
    StringBuilder out = new StringBuilder();
    try (BufferedReader reader =
        Files.newBufferedReader(Paths.get(args[1]), StandardCharsets.UTF_8)) {
      String line;
      while ((line = reader.readLine()) != null) {
        stemmer.setCurrent(line);
        stemmer.stem();
        out.append(stemmer.getCurrent()).append('\n');
      }
    }
    System.out.print(out);
  }
}
