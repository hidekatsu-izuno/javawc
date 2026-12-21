import java.util.Arrays;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

// reset(text) forces a fresh input transfer. reset() allows backing reuse.
public class RegexTransferBench {
    private static final Pattern ASCII = Pattern.compile("id=([0-9]+)");

    static void measure(String kind, String text, boolean fresh) {
        Matcher m = ASCII.matcher(text);
        long[] times = new long[9];
        int n = text.length();
        int repetitions = n < 1024 ? 500 : n < 8192 ? 80 : 12;
        int sum = 0;
        for (int round = -3; round < times.length; round++) {
            long start = System.nanoTime();
            for (int j = 0; j < repetitions; j++) {
                if (fresh) m.reset(text);
                else m.reset();
                if (m.find()) sum += m.end();
            }
            if (round >= 0) times[round] = (System.nanoTime() - start) / repetitions;
        }
        if (sum != n * repetitions * (times.length + 3)) throw new AssertionError(kind);
        Arrays.sort(times);
        System.out.println(kind + " " + n + " " + (fresh ? "fresh" : "reuse") + " " + times[4]);
    }

    public static void main(String[] args) {
        for (int size : new int[] {0, 32, 4096, 65535, 65536, 65537}) {
            String prefix = "é".repeat(Math.max(0, size - 6));
            for (int i = 0; i < 2; i++) {
                measure("latin", size == 0 ? "" : prefix + "ÿid=42", i == 0);
                if (size > 0) {
                    measure("first", "猫" + prefix + "id=42", i == 0);
                    measure("last", prefix + "猫id=42", i == 0);
                }
            }
        }
    }
}
