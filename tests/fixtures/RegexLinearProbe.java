import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexLinearProbe {
    static void check(String pattern, String input) {
        Pattern p = Pattern.compile(pattern);
        for (int mode = 0; mode < 4; mode++) {
            Matcher m = p.matcher(input);
            if (mode == 3) m.region(1, input.length() - 1);
            boolean found = mode == 0 ? m.matches() : mode == 1 ? m.lookingAt() : m.find();
            System.out.print(pattern + " " + mode + " " + found + " " + m.hitEnd() + " " + m.requireEnd());
            if (found) {
                for (int i = 0; i <= m.groupCount(); i++)
                    System.out.print(" " + m.start(i) + "-" + m.end(i) + "=" + m.group(i));
            }
            System.out.println();
        }
    }

    // Force the ordered VM by alternating widths, captures and failed branches
    // on the same Matcher. The saved result must survive every reset.
    static void reuse() {
        Matcher m = Pattern.compile("((猫)|(犬))+").matcher("猫犬猫");
        if (!m.matches()) throw new AssertionError();
        java.util.regex.MatchResult saved = m.toMatchResult();
        for (int round = 0; round < 2; round++) {
            for (String expr : new String[]{"猫|猫猫", "(猫+)(犬)?", "(猫猫)|(猫)", "((猫)|(犬))+",
                    "(?:猫|犬)+鳥", "((猫|猫猫)+?)(犬|猫)", "(鳥)?(?:猫|犬)+", "(😀|猫)(犬|猫)?"}) {
                m.usePattern(Pattern.compile(expr));
                for (String text : new String[]{"猫猫犬猫", "犬犬", "😀猫犬", "鳥猫猫", "猫", ""}) {
                    m.reset(text);
                    System.out.print(expr + " " + text);
                    while (m.find()) {
                        for (int i = 0; i <= m.groupCount(); i++)
                            System.out.print(" " + m.start(i) + "-" + m.end(i) + "=" + m.group(i));
                    }
                    System.out.println(" " + m.hitEnd() + "/" + m.requireEnd());
                }
            }
        }
        System.out.println(saved.group(1) + "/" + saved.group(2) + "/" + saved.group(3));
    }

    public static void main(String[] args) {
        reuse();
        check("(a|aa)+b", "aaaaaab");
        check("(aa|a)+?b", "aaaaaab");
        check("(a+)+b", "aaaaaac");
        check("((a)|(b))+", "aabba");
        check("(a{2,4}?)(a*)", "aaaaa");
        check("(a+?)(a+)", "aaaaa");
        check("(a$|a)", "aaa");
        check("(a$X|a)", "aaa");
        check("a|a$", "aaa");
        check("((?:猫|猫猫)+)(😀|x)", "猫猫😀鳥");
        check("((.)+?)x", "😀😀x");
        check("^(?:a|aa)+$", "aaaa");
        check("(/items/)([a-z]+|[0-9]+)(/[^/]+)?", "/items/abc/猫");
        check("((a)|a)(?=\\2)b", "aab");
        check("(?:(a)|a)(?!\\1)a", "aaa");
        check("(?:(a)|a)(?<=a)b", "aab");
        check("(?:a|(a))(?=\\1)a", "aaa");
        check("(?:a|a)(?=c)b", "aaa");
        check("(?:ab|a)++b", "aab");
        check("(a?)*b", "aab");
        check("(?:a{4097}|b)", "bbb");
    }
}
