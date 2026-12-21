import java.util.Arrays;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

// Measure matching and reset on an immutable input. Verify the accumulated
// offsets outside the timed region, including on the reference JDK.
public class RegexEngineBench {
    private static void run(String pattern, String text, int repetitions) {
        Matcher matcher = Pattern.compile(pattern).matcher(text);
        long[] times = new long[7];
        int checksum = 0;
        for (int round = -2; round < times.length; round++) {
            long start = System.nanoTime();
            for (int j = 0; j < repetitions; j++) {
                matcher.reset();
                if (matcher.find()) checksum += matcher.end();
            }
            if (round >= 0) times[round] = (System.nanoTime() - start) / repetitions;
        }
        if (checksum != text.length() * repetitions * (times.length + 2)) {
            throw new AssertionError(pattern);
        }
        Arrays.sort(times);
        System.out.println(pattern + " length=" + text.length() + " median=" + times[3] + " ns");
    }

    public static void main(String[] args) {
        run("(?<=ABC)X", "a".repeat(256) + "ABCX", 3);
        run("(?<=ABC)X", "a".repeat(512) + "ABCX", 2);
        run("(?<=([A-Z]{2,4}))X", "a".repeat(128) + "ABCX", 2);
        run("(?<=([A-Z]{2,4}))X", "a".repeat(256) + "ABCX", 2);
        run("(?<!(?:Z|Y[01]))X", "a".repeat(256) + "ABCX", 2);
        run("([a-z]+)ab", "a".repeat(4096) + "b", 60);
        run("日本語[0-9]+", "日".repeat(4096) + "日本語42", 60);
        run("id=([0-9]+)", "é".repeat(4096) + "id=42", 200);
    }
}
