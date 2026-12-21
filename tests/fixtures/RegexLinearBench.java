import java.util.Arrays;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

// Run on javawc alone. The reference JVM may exhaust its call stack at these lengths.
public class RegexLinearBench {
    static void measure(Pattern p, String text, boolean expected) {
        Matcher m = p.matcher(text);
        long[] times = new long[7];
        for (int i = -2; i < times.length; i++) {
            long start = System.nanoTime();
            boolean found = m.reset().find();
            long elapsed = System.nanoTime() - start;
            if (found != expected || (found && (m.start() != 0 || m.end() != text.length())))
                throw new AssertionError(text.length());
            if (i >= 0) times[i] = elapsed;
        }
        Arrays.sort(times);
        System.out.println(p + " length=" + text.length() + " found=" + expected + " median=" + times[3] + " ns");
    }

    public static void main(String[] args) {
        for (String expr : new String[]{"(猫|猫猫)+犬", "(猫+)+犬"}) {
            Pattern p = Pattern.compile(expr);
            for (int n = 1024; n <= 8192; n *= 2) {
                String prefix = "猫".repeat(n);
                measure(p, prefix + "犬", true);
                measure(p, prefix + "鳥", false);
            }
        }
    }
}
