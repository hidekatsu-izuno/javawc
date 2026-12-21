import java.util.regex.MatchResult;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexBehindProbe {
    private static void result(Matcher m, boolean found) {
        System.out.print(found + "/" + m.hitEnd() + "/" + m.requireEnd());
        if (found) {
            for (int i = 0; i <= m.groupCount(); i++)
                System.out.print(" " + m.start(i) + "-" + m.end(i));
        }
        System.out.println();
    }

    private static void check(String pattern, String text, int index) {
        System.out.println(pattern + " " + text.length());
        Pattern p = Pattern.compile(pattern);
        Matcher m = p.matcher(text);
        result(m, m.find());
        result(m, m.find(index));
        for (boolean transparent : new boolean[]{false, true}) {
            m.region(index, text.length()).useTransparentBounds(transparent);
            result(m, m.lookingAt());
            result(m, m.matches());
        }
    }

    public static void main(String[] args) {
        check("(?<=([A-Z]{2,4}))X", "abcABCX", 6);
        check("(?<!([A-Z]{2,4}))X", "abcABCX", 6);
        check("(?<=((?:abc|bc|c)))X", "abcX", 3);
        check("(?<!(?:Z|Y[01]))X", "Y1X", 2);
        check("(?<=(a{0,2}))X", "aaX", 2);
        check("(?<=([a-z]{2,4}))$", "abc", 3);
        check("(?<=([0-9]{2}))$", "1", 1);
        check("(?<!(zz))$", "", 0);
        check("(?<=(😀|.))X", "a😀X", 3);
        check("(?<=(.))X😀", "a😀X😀", 3);
        check("(?<=([éÿ]{1,3}))X", "ÿéX", 2);
        check("(?<=(.))X", "a😀X", 3);
        check("(?<=(a|ab))(?=(X))X", "abX", 2);
        check("(?<=([A-Z]{1,3}))X", "日ABX", 3);
        Matcher m = Pattern.compile("id=([0-9]+)").matcher("ÿéXid=12");
        for (int i = 0; i < 4; i++) m.reset().find();
        m.usePattern(Pattern.compile("(?<=([éÿ]{1,3}))X"));
        result(m, m.find(0));
        MatchResult copy = m.toMatchResult();
        for (int i = 0; i < 4; i++) {
            m.usePattern(Pattern.compile("(?=(?=(X))X)(X)")).reset();
            result(m, m.find());
            m.usePattern(Pattern.compile("(?!(Y))(?<!(Z))(X)")).reset();
            result(m, m.find());
            m.usePattern(Pattern.compile("(X)(?=X)")).reset();
            result(m, m.find());
        }
        System.out.println(copy.start() + "/" + copy.end() + "/" + copy.group(1));
    }
}
