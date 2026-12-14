import java.io.IOException;
import java.nio.CharBuffer;
import java.util.Locale;
import java.util.Scanner;

public class ScannerFragmentProbe implements Readable {
    final String source;
    int offset, reads, failAt = -1;
    boolean checked;

    ScannerFragmentProbe(String source) { this.source = source; }

    public int read(CharBuffer buffer) throws IOException {
        reads++;
        if (reads == failAt) {
            if (checked) throw new IOException("short input");
            throw new IllegalStateException("retry");
        }
        if (offset == source.length()) return -1;
        if (reads % 37 == 0) return 0;
        buffer.put(source.charAt(offset++));
        return 1;
    }

    static void show(String word, ScannerFragmentProbe input) {
        System.out.println(word.length() + "/" + word.hashCode() + "/" + input.offset + "/" + input.reads);
    }

    public static void main(String[] args) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < 1024; i++) b.append("日🎶a");
        String longText = b.toString();
        ScannerFragmentProbe input = new ScannerFragmentProbe("  \u3000" + longText + "\u2003word\u00a0end 45.6 ");
        try (Scanner sc = new Scanner(input).useLocale(Locale.US)) {
            System.out.println(sc.hasNext() + "/" + input.reads);
            show(sc.next(), input);
            show(sc.next("word.*"), input);
            System.out.println(sc.hasNextDouble() + "/" + sc.nextDouble() + "/" + input.offset);
        }
        input = new ScannerFragmentProbe(longText + "\r\nx\rY\u0085p\u2028q\u2029end");
        try (Scanner sc = new Scanner(input)) {
            while (sc.hasNextLine()) show(sc.nextLine(), input);
        }
        input = new ScannerFragmentProbe("abc\rxy\nz\n");
        try (Scanner sc = new Scanner(input)) {
            show(sc.findInLine("bc"), input);
            show(sc.nextLine(), input);
            show(sc.nextLine(), input);
        }
        input = new ScannerFragmentProbe("one::two::three");
        try (Scanner sc = new Scanner(input).useDelimiter("::")) {
            while (sc.hasNext()) show(sc.next(), input);
        }
        input = new ScannerFragmentProbe("partial");
        input.failAt = 5;
        input.checked = true;
        try (Scanner sc = new Scanner(input)) {
            show(sc.next(), input);
            System.out.println(sc.ioException().getMessage());
        }
        input = new ScannerFragmentProbe("abcdef gh");
        input.failAt = 4;
        try (Scanner sc = new Scanner(input)) {
            try { sc.next(); } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
            System.out.println(input.offset + "/" + sc.ioException());
        }
    }
}
