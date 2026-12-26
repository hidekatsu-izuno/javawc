import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class MatcherRegionProbe {
    static void check(Matcher matcher, StringBuilder input) {
        input.append("b");
        System.out.println(matcher.regionEnd() + " " + matcher.matches());
        matcher.reset();
        System.out.println(matcher.regionEnd() + " " + matcher.matches());
    }

    public static void main(String[] args) {
        Pattern pattern = Pattern.compile("(a)");
        StringBuilder input = new StringBuilder("a");
        check(pattern.matcher(input), input);
        input = new StringBuilder("a");
        check(pattern.matcher("").reset(input), input);
        Matcher matcher = pattern.matcher("a");
        System.out.println(matcher.find() + " " + matcher.group(1));
        input.setLength(1);
        check(matcher.reset(input), input);
        matcher.reset("a");
        System.out.println(matcher.matches() + " " + matcher.group(1));
        // Warm up the ASCII matcher, then reset before asking for end flags.
        Pattern greedy = Pattern.compile("a+");
        for (int i = 0; i < 5; i++) {
            Matcher m = greedy.matcher("aaa");
            m.matches();
            if (i % 2 == 0) m.reset(); else m.reset("b");
            System.out.println(m.hitEnd() + " " + m.requireEnd());
        }
    }
}
