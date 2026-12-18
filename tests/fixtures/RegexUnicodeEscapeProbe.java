import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

public class RegexUnicodeEscapeProbe {
    static void scan(String expression, String input, int from, int to, boolean transparent) {
        System.out.print(expression + " " + from + "-" + to + " " + transparent);
        try {
            Matcher m = Pattern.compile(expression).matcher(input).region(from, to)
                    .useTransparentBounds(transparent);
            while (m.find()) {
                System.out.print(" " + m.start() + ":" + m.end() + "/" + m.hitEnd() + "/" + m.requireEnd());
            }
            System.out.println(" end " + m.hitEnd() + "/" + m.requireEnd());
        } catch (PatternSyntaxException e) {
            System.out.println(" " + e.getDescription() + " at " + e.getIndex());
        }
    }
    static void scan(String expression, String input) {
        scan(expression, input, 0, input.length(), false);
    }
    public static void main(String[] args) {
        String text = "ae\u0301😀b";
        for (String p : new String[]{
                "\\N{LATIN SMALL LETTER A}", "\\N{ grinning face }", "(?i)\\N{latin capital letter b}",
                "[\\N{LATIN SMALL LETTER A}-\\N{LATIN SMALL LETTER E}]+", "(?x)\\N{GRINNING FACE}",
                "\\N{COMBINING ACUTE ACCENT}", "\\N{MELTING FACE}", "\\N{bad name}", "\\N{}",
                "\\N", "\\Nx", "\\N{broken", "\\N{", "\\b{g}", "\\b{g", "\\b{gX}", "\\b{2}",
                "\\b{g}\\X", "\\X\\b{g}"}) scan(p, text);
        scan("\\N{MELTING FACE}", "🫠");
        scan("\\b{g}", "a\u0301\r\n👩‍💻🇯🇵🇺🇸");
        scan("\\b{g}", "");
        scan("\\b{g}", "a\u0301b", 1, 2, false);
        scan("\\b{g}", "a\u0301b", 1, 2, true);
        scan("\\b{g}", "😀a", 1, 3, true);
        scan("\\b{g}(?:x|yz){2}", "x");
        scan("\\b{g}(?:x|yz){2}", "xyz");
        scan("\\b{g}(?:x|)", "x");
        scan("\\b{g}(?=x)", "abc");
        scan("\\b{g}(x*)\\1", "xxx");
        scan("\\b", "a\u0301-b\u0301");
    }
}
