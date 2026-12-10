import java.io.IOException;
import java.io.LineNumberReader;
import java.io.StringReader;
import java.util.Arrays;
import java.util.stream.Collectors;

public final class LineNumberReaderProbe {
    private interface Action {
        Object run() throws Exception;
    }

    private static LineNumberReader reader(String text, int capacity) {
        return new LineNumberReader(new StringReader(text), capacity);
    }

    private static void attempt(String label, Action action) {
        try {
            System.out.println(label + " " + action.run());
        } catch (Exception error) {
            System.out.println(label + " " + error.getClass().getSimpleName() + " " + error.getMessage());
        }
    }

    private static String one(LineNumberReader reader) throws IOException {
        return reader.read() + ":" + reader.getLineNumber();
    }

    private static void singleAndBulk() throws Exception {
        String mixed = "a\r\nb\rc\nd";
        try (LineNumberReader reader = reader(mixed, 1)) {
            StringBuilder result = new StringBuilder();
            for (int index = 0; index < 9; index++)
                result.append(one(reader)).append(' ');
            System.out.println("single " + result);
        }
        try (LineNumberReader reader = reader(mixed, 1)) {
            for (int index = 0; index < 6; index++) {
                char[] chars = {'_', 0, 0, '_'};
                int count = reader.read(chars, 1, 2);
                System.out.println("bulk " + count + " " + (int) chars[0] + " " + (int) chars[1]
                        + " " + (int) chars[2] + " " + (int) chars[3] + " " + reader.getLineNumber());
            }
        }
        try (LineNumberReader reader = reader("abc", 1)) {
            String first = one(reader);
            long skipped = reader.skip(2);
            System.out.println("skip unterminated " + first + " " + skipped + " " + one(reader));
        }
        try (LineNumberReader reader = reader("\r\n\n\rxy\r\nlast", 1)) {
            int first = reader.read();
            System.out.println("mixed ignore LF " + first + " " + reader.readLine().length() + " " + reader.getLineNumber());
            System.out.println("mixed CR " + one(reader) + " " + reader.readLine() + " " + reader.getLineNumber());
            System.out.println("tail " + reader.readLine() + " " + reader.getLineNumber() + " " + one(reader));
        }
    }

    private static void marks() throws Exception {
        try (LineNumberReader reader = reader("a\r\nbc\nlast", 2)) {
            reader.setLineNumber(41);
            System.out.println("set line " + one(reader) + " " + one(reader));
            reader.mark(10);
            System.out.println("after mark " + one(reader) + " " + reader.readLine() + " " + reader.getLineNumber());
            reader.setLineNumber(-7);
            reader.reset();
            System.out.println("after reset " + reader.getLineNumber() + " " + reader.readLine() + " " + reader.getLineNumber());
            reader.mark(10);
            System.out.println("marked tail " + reader.readLine() + " " + reader.getLineNumber() + " " + one(reader));
            reader.reset();
            System.out.println("replayed tail " + reader.readLine() + " " + reader.getLineNumber());
        }
        try (LineNumberReader reader = reader("\r\nx", 1)) {
            one(reader);
            attempt("mark next LF", () -> { reader.mark(-1); return one(reader); });
            attempt("reset invalid mark", () -> { reader.reset(); return 0; });
        }
        try (LineNumberReader reader = reader("a", 1)) {
            attempt("negative mark", () -> { reader.mark(-1); return 0; });
            attempt("unmarked reset", () -> { reader.reset(); return 0; });
            attempt("negative skip", () -> reader.skip(-1));
            attempt("negative range", () -> reader.read(new char[2], 0, -1));
        }
    }

    private static void inherited() throws Exception {
        try (LineNumberReader reader = new LineNumberReader(new StringReader("first\r\nsecond\rlast"))) {
            System.out.println("stream " + reader.lines().collect(Collectors.joining("|"))
                    + " " + reader.getLineNumber());
        }
        try (LineNumberReader reader = reader("x\r\ny", 1)) {
            System.out.println("ready " + reader.ready() + " " + reader.markSupported());
            System.out.println("skip lines " + reader.skip(3) + " " + reader.getLineNumber() + " " + one(reader));
            reader.close();
            attempt("closed read", reader::read);
            attempt("closed read line", reader::readLine);
            attempt("closed skip zero", () -> reader.skip(0));
        }
        try (LineNumberReader reader = reader("", 1)) {
            System.out.println("empty " + reader.readLine() + " " + one(reader) + " " + Arrays.toString(new char[0]));
        }
        attempt("null reader", () -> new LineNumberReader(null));
        attempt("zero buffer", () -> reader("x", 0));
    }

    public static void main(String[] args) throws Exception {
        singleAndBulk();
        marks();
        inherited();
    }
}
