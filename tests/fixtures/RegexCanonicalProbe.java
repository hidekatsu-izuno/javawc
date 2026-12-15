import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexCanonicalProbe {
    static void check(String source, String input, int flags) {
        Pattern pattern;
        try {
            pattern = Pattern.compile(source, flags);
        } catch (java.util.regex.PatternSyntaxException e) {
            System.out.println(e.getDescription() + " " + e.getIndex() + " " + e.getPattern());
            return;
        }
        Matcher matcher = pattern.matcher(input);
        System.out.println(pattern.flags() + " " + matcher.matches());
        matcher.reset();
        while (matcher.find()) {
            System.out.println(matcher.start() + " " + matcher.end() + " " + matcher.group().length());
        }
    }
    public static void main(String[] args) {
        int canon = Pattern.CANON_EQ;
        check("å", "a\u030a", canon);
        check("a\u030a+", "åa\u030a", canon);
        check("(é)+", "\ud83d\ude00e\u0301é", canon);
        check("ấ", "a\u0302\u0301", canon);
        check("ṩ", "s\u0307\u0323", canon);
        check("가", "\u1100\u1161", canon);
        check("[å]", "a\u030a", canon);
        check("[a\u030a]", "å", canon);
        check("[a]", "a\u030a", canon);
        check("\\p{L}+", "e\u0301", canon);
        check("\\p{L}\\p{M}", "e\u0301", canon);
        check("(?c)é", "e\u0301", 0);
        check("(?c)[é]", "e\u0301", 0);
        check("é", "e\u0301", canon | Pattern.LITERAL);
        check("é", "E\u0301", canon | Pattern.CASE_INSENSITIVE);
        check("é", "É", canon | Pattern.CASE_INSENSITIVE);
        check("é", "É", canon | Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE);
        check("é", "e\u0301", 0);
        check("\ud800", "\ud800", canon);
    }
}
