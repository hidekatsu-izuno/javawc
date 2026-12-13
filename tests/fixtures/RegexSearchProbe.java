import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexSearchProbe {
    private static void scan(Matcher matcher) {
        int count = 0, hash = 0;
        while (matcher.find()) {
            count++;
            hash = 31 * hash + matcher.start() * 17 + matcher.end();
            if (matcher.groupCount() > 0) hash += matcher.start(1);
        }
        System.out.println(count + "/" + hash + "/" + matcher.hitEnd() + "/" + matcher.requireEnd());
    }

    public static void main(String[] args) {
        Pattern ids = Pattern.compile("id=([0-9]+)");
        StringBuilder text = new StringBuilder();
        for (int i = 0; i < 128; i++) text.append("id=17 iiiiiiiiiiiiiiiiiiiiiiiiii");
        Matcher m = ids.matcher(text.toString());
        scan(m);
        scan(m.reset().region(4, 2030));
        scan(m.reset("id=1 ...."));
        scan(m.reset(".... id=2"));
        System.out.println(m.find(0) + "/" + m.group(1));
        StringBuilder live = new StringBuilder("id=3 xd=4");
        m.reset(live);
        System.out.println(m.find());
        live.setCharAt(5, 'i');
        scan(m);
        scan(Pattern.compile("aa(?=b)").matcher("aaab"));
        scan(Pattern.compile("abc$").matcher("😀abc"));
        scan(Pattern.compile("abc").matcher("\u6100\u0000abcab"));
        scan(Pattern.compile("(?i)abc").matcher("ABC"));
        scan(Pattern.compile("abc|def").matcher("defabc"));
        scan(Pattern.compile("(?=a)").matcher("aaa"));
    }
}
