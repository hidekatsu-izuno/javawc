import java.io.ByteArrayInputStream;
import java.io.Closeable;
import java.io.IOException;
import java.io.StringReader;
import java.nio.CharBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Scanner;

public class ScannerStreamProbe {
    static class Pieces implements Readable, Closeable {
        final String[] chunks;
        int calls;
        int closed;
        IOException failure;
        Pieces(String... input) { chunks = input; }
        public int read(CharBuffer dst) throws IOException {
            int index = calls++;
            if (index == chunks.length) {
                if (failure != null) throw failure;
                return -1;
            }
            String part = chunks[index];
            dst.put(part);
            return part.length();
        }
        public void close() throws IOException {
            closed++;
            if (failure != null) throw new IOException("closing");
        }
    }

    static class Bytes extends ByteArrayInputStream {
        int closed;
        Bytes(byte[] data) { super(data); }
        public int read(byte[] target, int offset, int count) {
            return super.read(target, offset, Math.min(count, 1));
        }
        public int available() { return 0; }
        public void close() { closed++; }
    }

    static void incremental() {
        Pieces input = new Pieces("", "ab", "cd ", "Tr", "ue ", "tail");
        Scanner scanner = new Scanner(input);
        System.out.println(input.calls);
        System.out.println(scanner.hasNext() + "/" + input.calls);
        System.out.println(scanner.next() + "/" + input.calls);
        System.out.println(scanner.hasNextBoolean() + "/" + scanner.nextBoolean() + "/" + input.calls);
        System.out.println(scanner.next() + "/" + scanner.hasNext() + "/" + input.calls);
        scanner.close();
        scanner.close();
        System.out.println(input.closed + "/" + scanner.ioException());

        Pieces lines = new Pieces("ab\r", "\ncd", "\nef\r", "gh");
        try (Scanner sc = new Scanner(lines)) {
            while (sc.hasNextLine()) System.out.println("[" + sc.nextLine() + "]");
        }
        try (Scanner sc = new Scanner(new Pieces("a:", ":b:", ":c")).useDelimiter("::")) {
            while (sc.hasNext()) System.out.println(sc.next());
        }
    }

    static void errors() {
        Pieces src = new Pieces("partial");
        src.failure = new IOException("reading");
        Scanner sc = new Scanner(src);
        System.out.println(sc.next() + "/" + sc.hasNext() + "/" + (sc.ioException() == src.failure));
        sc.close();
        System.out.println(sc.ioException().getMessage());
    }

    public static void main(String[] args) {
        incremental();
        errors();
        try (Scanner sc = new Scanner(new StringReader("reader input"))) {
            System.out.println(sc.nextLine());
        }
        try (Scanner sc = new Scanner(CharBuffer.wrap("buffer input"))) {
            System.out.println(sc.next() + "/" + sc.next());
        }
        try (Scanner sc = new Scanner(new ByteArrayInputStream(new byte[]{'o', 'k'}))) {
            System.out.println(sc.next());
        }
        byte[] utf8 = "中文 café".getBytes(StandardCharsets.UTF_8);
        try (Scanner sc = new Scanner(new ByteArrayInputStream(utf8), "UTF-8")) {
            System.out.println(sc.next() + "/" + sc.nextLine());
        }
        try {
            new Scanner(new ByteArrayInputStream(utf8), "not-a-charset");
        } catch (IllegalArgumentException expected) {
            System.out.println("bad charset");
        }
        Bytes bytes = new Bytes("あ🎶 cat".getBytes(StandardCharsets.UTF_8));
        Scanner fragmented = new Scanner(bytes, "UTF-8");
        System.out.println(fragmented.next() + "/" + fragmented.next() + "/" + fragmented.hasNext());
        fragmented.close();
        fragmented.close();
        System.out.println(bytes.closed);
        StringBuilder text = new StringBuilder("first ");
        for (int i = 0; i < 2600; i++) text.append('x');
        text.append(" end");
        try (Scanner sc = new Scanner(new StringReader(text.toString()))) {
            System.out.println(sc.next() + "/" + sc.next().length() + "/" + sc.next());
        }
    }
}
