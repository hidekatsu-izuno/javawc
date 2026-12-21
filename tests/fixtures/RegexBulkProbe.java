import java.nio.file.*;
import java.util.Arrays;
import java.util.regex.*;

public class RegexBulkProbe {
    static String repeat(char c, int n) {
        char[] chars = new char[n];
        Arrays.fill(chars, c);
        return new String(chars);
    }

    static void result(Matcher m) {
        String first = m.replaceFirst("${digits}-$0");
        System.out.println(first.hashCode() + "/" + m.start() + "/" + m.end() + "/" + m.group());
        String all = m.replaceAll("$1/猫/$0");
        System.out.println(all.hashCode() + "/" + m.find() + "/" + m.hitEnd());
        try {
            m.replaceAll("$9");
        } catch (IndexOutOfBoundsException ex) {
            System.out.println(m.group(1));
        }
        System.out.println(m.replaceAll("x").hashCode());
    }

    public static void main(String[] args) {
        PathMatcher pm = FileSystems.getDefault().getPathMatcher("regex:[a-z]+[0-9]+");
        Pattern p = Pattern.compile("id=(?<digits>[0-9]+)");
        if (args.length == 0) {
            for (int i = 0; i < 4; i++) {
                for (String s : new String[]{"a2", "abc7", "abc7x", "éa2", "a猫2", "aš2", "a💻2"}) {
                    System.out.println(s + "/" + pm.matches(Paths.get(s)));
                }
            }
            Matcher m = p.matcher("");
            for (String s : new String[]{"ÿid=8\u0000éid=77ÿ", "猫id=1💻id=88\ud800", repeat('a', 65530) + "id=1234",
                    repeat('ÿ', 1024) + "id=1" + repeat('é', 1025) + "id=7" + repeat('ÿ', 2048)}) {
                m.reset(s);
                m.find();
                result(m);
                m.reset(s).region(1, s.length());
                result(m);
            }
            m.reset("ÿid=1éÿ");
            m.find();
            m.usePattern(Pattern.compile("(ÿ)|(é)"));
            System.out.println(m.replaceAll("$2$1$0").hashCode());
            m.usePattern(Pattern.compile("(?=ÿ)"));
            System.out.println(m.replaceFirst("💻").hashCode());
            m.usePattern(p);
            StringBuilder b = new StringBuilder("id=123");
            m.reset(b).find();
            b.replace(0, b.length(), "id=567");
            result(m);
            return;
        }
        for (int n : new int[]{32, 4096, 65536}) {
            String a = repeat('a', n - 1);
            for (String prefix : new String[]{"a", "猫"}) {
                Path path = Paths.get(prefix + a + "7");
                String text = prefix + repeat('é', n - 6) + "id=42";
                Matcher m = p.matcher(text);
                if (!m.find()) throw new AssertionError();
                for (int mode = 0; mode < 3; mode++) {
                    if (mode == 2) m.usePattern(Pattern.compile("missing"));
                    int reps = n < 1024 ? 100 : 10;
                    long[] times = new long[7];
                    int count = 0;
                    for (int round = -2; round < times.length; round++) {
                        long start = System.nanoTime();
                        for (int i = 0; i < reps; i++) {
                            if (mode == 0) count += pm.matches(path) ? 1 : 0;
                            else count += m.replaceAll(mode == 1 ? "$1" : "$0").length();
                        }
                        if (round >= 0) times[round] = (System.nanoTime() - start) / reps;
                    }
                    int expected = mode == 0 ? (prefix.equals("a") ? 1 : 0) : mode == 1 ? n - 3 : n;
                    if (count != expected * reps * 9) throw new AssertionError();
                    Arrays.sort(times);
                    System.out.println(n + " " + prefix + " " + mode + " " + times[3]);
                }
            }
        }
    }
}
