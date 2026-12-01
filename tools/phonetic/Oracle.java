import java.io.BufferedReader;
import java.io.InputStreamReader;

import org.apache.commons.codec.language.Caverphone2;
import org.apache.commons.codec.language.ColognePhonetic;
import org.apache.commons.codec.language.DaitchMokotoffSoundex;
import org.apache.commons.codec.language.DoubleMetaphone;
import org.apache.commons.codec.language.Metaphone;
import org.apache.commons.codec.language.Nysiis;
import org.apache.commons.codec.language.RefinedSoundex;
import org.apache.commons.codec.language.Soundex;

/**
 * Reads the shared phonetic script on stdin and prints, for each case, the code
 * Apache Commons Codec itself produces.
 *
 * Each line is tab-separated: {@code <encoder>\t<word>}. Output is:
 * {@code <encoder>\t<word> => <code>}.
 */
public class Oracle {
  public static void main(String[] args) throws Exception {
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, "UTF-8"));
    StringBuilder out = new StringBuilder();
    String line;
    while ((line = in.readLine()) != null) {
      if (line.isEmpty()) {
        continue;
      }
      String[] parts = line.split("\t", -1);
      String encoder = parts[0];
      String word = parts.length > 1 ? parts[1] : "";
      String code;
      try {
        code = encode(encoder, word);
      } catch (RuntimeException e) {
        code = "<error>";
      }
      out.append(encoder).append('\t').append(word).append(" => ").append(code).append('\n');
    }
    System.out.print(out);
  }

  /** Encodes {@code word} with the named encoder. */
  static String encode(String encoder, String word) {
    switch (encoder) {
      case "Soundex":
        return new Soundex().encode(word);
      case "SoundexSimplified":
        return Soundex.US_ENGLISH_SIMPLIFIED.encode(word);
      case "SoundexGenealogy":
        return Soundex.US_ENGLISH_GENEALOGY.encode(word);
      case "RefinedSoundex":
        return new RefinedSoundex().encode(word);
      case "Caverphone2":
        return new Caverphone2().encode(word);
      case "ColognePhonetic":
        return new ColognePhonetic().encode(word);
      case "Nysiis":
        return new Nysiis().encode(word);
      case "NysiisLoose":
        return new Nysiis(false).encode(word);
      case "Metaphone":
        return new Metaphone().encode(word);
      case "Metaphone8": {
        Metaphone metaphone = new Metaphone();
        metaphone.setMaxCodeLen(8);
        return metaphone.encode(word);
      }
      case "DoubleMetaphone":
        return new DoubleMetaphone().encode(word);
      case "DoubleMetaphoneAlt":
        return new DoubleMetaphone().doubleMetaphone(word, true);
      case "DaitchMokotoff":
        return new DaitchMokotoffSoundex().encode(word);
      case "DaitchMokotoffSoundex":
        return new DaitchMokotoffSoundex().soundex(word);
      case "DaitchMokotoffNoFolding":
        return new DaitchMokotoffSoundex(false).soundex(word);
      default:
        return "?";
    }
  }
}
