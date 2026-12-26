import java.util.regex.*;
import java.util.Arrays;

public class OpenJdkRegexProbe {
    interface Check { boolean run(); }
    static void check(int id, Check c) {
        boolean ok = false;
        try { ok = c.run(); } catch (Exception e) { System.out.println(e); }
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
    }
    static boolean capture(String pattern, String input, int n, String expected) {
        Matcher m = Pattern.compile(pattern).matcher(input);
        return m.matches() && java.util.Objects.equals(m.group(n), expected);
    }
    public static void main(String[] args) {
        check(8396961, () -> Pattern.matches(".?\\b{g}b","ab"));
        check(8394801, () -> !Pattern.matches("\\X", "a\uD805\uDF20"));
        check(8394579, () -> Pattern.compile("(?<=\\x{1F600})<").matcher("😀<").find());
        check(8391882, () -> Pattern.matches("[b&&[a]&]","b") == Pattern.matches("[Ā&&[a]&]","Ā"));
        check(8391732, () -> Pattern.matches("(?x)[a&&&[b])]","b") == Pattern.matches("(?x)[a&&& [b])]","b"));
        check(8390449, () -> {
            Matcher m = Pattern.compile("(a)").matcher("xa");
            m.find(); m.usePattern(Pattern.compile("x"));
            return m.start() == m.start(0) && m.end() == m.end(0);
        });
        check(8384137, () -> !Pattern.compile("\\b").matcher("迣\u030c\u030c").find());
        check(8383667, () -> Pattern.compile("(?<=(?:a|b){1})c").matcher("ac").find());
        check(8350789, () -> {
            try { Pattern.compile("a{2}{3}"); return false; } catch(PatternSyntaxException ok) {return true;}
        });
        check(8244492, () -> Pattern.matches("(?i)[\\p{Lower}]", "C"));
        check(8217977, () -> {
            Matcher m = Pattern.compile("\\x{D83C}").matcher("\ud83c");
            return m.find() && m.requireEnd();
        });
        check(8217501, () -> {
            Matcher m = Pattern.compile("\\x{1F30C}").matcher("\ud83c");
            return !m.lookingAt() && m.hitEnd();
        });
        check(8191916, () -> Arrays.equals("a😀b".split(""),new String[]{"a","😀","b"}));
        check(8187083, () -> capture("(?=(\\d))|\\d", "4",1,null));
        check(8187082, () -> capture("(?:([a-z]([a-z]))+?|[a-z]+)[a-z]", "abcd",2,null));
        check(8187080, () -> capture("([a-z]([a-z]))+[a-z][a-z]", "abcdef",2,"d"));
        check(8179668, () -> !Pattern.compile("[^\\x{10000}]").matcher("\ud800\udc00").find());
        check(8035042, () -> {
            Matcher m = Pattern.compile("\\z").matcher("");
            return m.find() && m.requireEnd();
        });
        check(8033663, () -> Pattern.matches("(?x)a#comment\u2028b","ab"));
    }
}
