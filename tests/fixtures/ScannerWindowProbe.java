import java.nio.CharBuffer;
import java.util.Scanner;

public class ScannerWindowProbe implements Readable {
    private final String input;
    private final int step;
    private int offset, reads;
    private CharBuffer previous;
    private int allocations;

    ScannerWindowProbe(String input, int step) {
        this.input = input;
        this.step = step;
    }

    public int read(CharBuffer dest) {
        reads++;
        if (previous != dest) allocations++;
        previous = dest;
        if (reads < 10) System.out.println(dest.position() + "/" + dest.limit());
        if (offset == input.length()) return -1;
        int count = Math.min(input.length() - offset, Math.min(step, dest.remaining()));
        dest.put(input, offset, offset + count);
        offset += count;
        return count;
    }

    private static void test(String text, int step) {
        ScannerWindowProbe source = new ScannerWindowProbe(text, step);
        try (Scanner sc = new Scanner(source)) {
            while (sc.hasNext()) {
                String token = sc.next();
                System.out.println(token.length() + "/" + token.hashCode());
            }
        }
        System.out.println("reads " + source.reads + " buffers " + source.allocations);
    }

    public static void main(String[] args) {
        StringBuilder token = new StringBuilder();
        for (int i = 0; i < 65536; i++) token.append((char) ('a' + i % 26));
        test(token.toString(), Integer.MAX_VALUE);
        test("first " + token + " last", Integer.MAX_VALUE);
        test("x " + token.substring(0, 3300) + " end", 211);
    }
}
