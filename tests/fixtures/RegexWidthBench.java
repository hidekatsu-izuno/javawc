import java.util.Arrays;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

public class RegexWidthBench {
    static final Pattern ASCII = Pattern.compile("id=([0-9]+)");
    static final Pattern GENERAL = Pattern.compile("(?<=é)id=(\\d+)");
    static void run(String label, String text, int loops) {
        Matcher m = ASCII.matcher(text);
        long[] times = new long[7];
        for (int round = -2; round < times.length; round++) {
            long start = System.nanoTime();
            for (int j = 0; j < loops; j++) {
                m.reset().usePattern(ASCII);
                if (!m.find() || !m.hitEnd()) throw new AssertionError(label);
                m.reset().usePattern(GENERAL);
                if (!m.find() || m.end() != text.length()) throw new AssertionError(label);
            }
            if (round >= 0) times[round] = (System.nanoTime() - start) / loops;
        }
        Arrays.sort(times);
        System.out.println(label + " " + text.length() + " median=" + times[3] + " ns");
    }
    public static void main(String[] args) {
        for (int size : new int[]{32, 4096, 65535, 65536, 65537}) {
            int loops = size < 10000 ? 60 : 6;
            run("latin", "é".repeat(size - 5) + "id=42", loops);
            run("wide", "日".repeat(size - 6) + "éid=42", loops);
        }
    }
}
