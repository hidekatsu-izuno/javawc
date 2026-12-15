import java.util.regex.*;

public class RegexCanonicalSyntaxProbe {
    static void check(String source, String... inputs) {
        try {
            Pattern pattern = Pattern.compile(source, Pattern.CANON_EQ);
            for (String input : inputs) {
                Matcher matcher = pattern.matcher(input);
                boolean matched = matcher.matches();
                System.out.println(source + " " + input + " " + matched + " " + matcher.hitEnd());
            }
        } catch (PatternSyntaxException e) {
            System.out.println(source + " " + e.getDescription() + " " + e.getIndex() + " " + e.getPattern());
        }
    }
    public static void main(String[] args) {
        check("\\Qé\\E", "é", "e\u0301", "(?:é|e\u0301)");
        check("\\Qe\u0301\\E", "é", "e\u0301", "(?:e\u0301|é)");
        check("\\Q[é]\\E", "[é]", "[e\u0301]");
        check("\\é", "é", "e\u0301");
        check("\\u00E9", "é", "e\u0301");
        check("\\x{e9}", "é", "e\u0301");
        check("e\\u0301", "é", "e\u0301");
        check("\\\\é", "\\é", "\\e\u0301");
        check("é(", "");
        check(")", "");
        check("a)", "");
        check("a{b}", "");
        StringBuilder marks = new StringBuilder("e");
        for (int i = 0; i < 128; i++) marks.append('\u0301');
        check("[é]\\p{M}*", marks.toString());
        check("é\\p{M}*", marks.toString());
        check("a\u030a[", "");
        check("é\\p{Invalid}", "");
        check("é", "x", "e", "e\u0300", "e\u0301");
        check("e\u0301", "é", "x", "e", "e\u0300");
        check("ṩ", "s\u0323\u0307", "s\u0307\u0323", "ṡ\u0323", "ṣ\u0307");
        check("a\u0301\u0301\u0301\u0301", "á\u0301\u0301\u0301", "a\u0301\u0301\u0301");
        check("[a\u030a\u0301]", "ǻ", "a\u030a\u0301");
        check("[e\u0301\u0323]", "ẹ", "é", "e", "\u0301");
    }
}
