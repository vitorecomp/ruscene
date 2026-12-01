import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.util.TreeSet;

import org.apache.commons.codec.language.bm.Lang;
import org.apache.commons.codec.language.bm.Languages;
import org.apache.commons.codec.language.bm.NameType;
import org.apache.commons.codec.language.bm.PhoneticEngine;
import org.apache.commons.codec.language.bm.RuleType;

/**
 * Reads the shared Beider-Morse script on stdin and prints, for each case, the
 * encoding Apache Commons Codec itself produces.
 *
 * Each line is tab-separated: {@code <encoder>\t<word>}. Output is:
 * {@code <encoder>\t<word> => <encoding>}.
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

  /** Encodes {@code word} with the named configuration. */
  static String encode(String encoder, String word) {
    switch (encoder) {
      case "AshApprox":
        return engine(NameType.ASHKENAZI, RuleType.APPROX).encode(word);
      case "AshExact":
        return engine(NameType.ASHKENAZI, RuleType.EXACT).encode(word);
      case "GenApprox":
        return engine(NameType.GENERIC, RuleType.APPROX).encode(word);
      case "GenExact":
        return engine(NameType.GENERIC, RuleType.EXACT).encode(word);
      case "SepApprox":
        return engine(NameType.SEPHARDIC, RuleType.APPROX).encode(word);
      case "SepExact":
        return engine(NameType.SEPHARDIC, RuleType.EXACT).encode(word);
      case "GenApproxFirst":
        return new PhoneticEngine(NameType.GENERIC, RuleType.APPROX, false).encode(word);
      case "GenApproxSmall":
        return new PhoneticEngine(NameType.GENERIC, RuleType.APPROX, true, 2).encode(word);
      case "GuessLangAsh":
        return Lang.instance(NameType.ASHKENAZI).guessLanguage(word);
      case "GuessLangGen":
        return Lang.instance(NameType.GENERIC).guessLanguage(word);
      case "GuessLangSep":
        return Lang.instance(NameType.SEPHARDIC).guessLanguage(word);
      case "GuessLangsGen":
        return sorted(Lang.instance(NameType.GENERIC).guessLanguages(word));
      default:
        return "?";
    }
  }

  private static PhoneticEngine engine(NameType nameType, RuleType ruleType) {
    return new PhoneticEngine(nameType, ruleType, true);
  }

  /** Renders a language set with a stable order. */
  static String sorted(Languages.LanguageSet languages) {
    if (languages instanceof Languages.SomeLanguages) {
      return new TreeSet<>(((Languages.SomeLanguages) languages).getLanguages()).toString();
    }
    return languages.toString();
  }
}
