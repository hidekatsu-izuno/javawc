import java.io.CharArrayWriter;
import java.io.IOException;
import java.io.StringWriter;
import java.io.Writer;

public final class CharArrayWriterProbe {
    static final class Exposed extends CharArrayWriter {
        StringBuilder calls = new StringBuilder();

        Exposed() { super(); }
        Exposed(int size) { super(size); }
        char[] storage() { return buf; }
        int count() { return count; }

        void replace(char[] storage, int size) {
            buf = storage;
            count = size;
        }

        @Override
        public void write(int unit) {
            calls.append("unit;");
            super.write(unit);
        }

        @Override
        public void write(String text, int start, int length) {
            calls.append("range;");
            super.write(text, start, length);
        }

        @Override
        public void write(String text) throws IOException {
            calls.append("full;");
            super.write(text);
        }

        @Override
        public CharArrayWriter append(CharSequence sequence) {
            calls.append("sequence;");
            return super.append(sequence);
        }
    }

    interface Action { void run() throws IOException; }

    private static String units(char[] text) {
        StringBuilder output = new StringBuilder();
        for (char unit : text) {
            if (output.length() != 0) {
                output.append(',');
            }
            output.append(Integer.toHexString(unit));
        }
        return output.toString();
    }

    private static void failure(String operation, Action action, Exposed writer) throws IOException {
        try {
            action.run();
            throw new AssertionError("Unexpected success: " + operation);
        } catch (IllegalArgumentException | IndexOutOfBoundsException | NullPointerException expected) {
            System.out.println(operation + "|" + expected.getClass().getName() + "|" + expected.getMessage()
                    + "|" + writer.storage().length + "|" + writer.size());
        }
    }

    public static void main(String[] args) throws Exception {
        Exposed writer = new Exposed(0);
        System.out.println("initial|" + new Exposed().storage().length + "|" + writer.storage().length);
        writer.write(0x10041);
        System.out.println("first|" + writer.size() + "|" + writer.storage().length);
        writer.write(new char[] {'-', 'B', 0xd800, '-'}, 1, 2);
        writer.write("aCDz", 1, 2);
        System.out.println("grown|" + writer.size() + "|" + writer.count() + "|" + writer.storage().length
                + "|" + units(writer.toCharArray()));
        char[] snapshot = writer.toCharArray();
        snapshot[0] = '?';
        String original = writer.toString();
        System.out.println("snapshots|" + units(snapshot) + "|" + units(original.toCharArray()));

        Writer base = writer;
        Appendable appendable = writer;
        writer.calls.setLength(0);
        base.write("E");
        System.out.println("base-write|" + writer.calls);
        writer.calls.setLength(0);
        System.out.println("append-identity|" + (base.append('F') == writer)
                + "|" + (appendable.append((CharSequence) null) == writer)
                + "|" + (writer.append("wGHk", 1, 3) == writer));
        System.out.println("append-dispatch|" + writer.calls);
        System.out.println("append-data|" + units(writer.toCharArray()));

        checkCopy(writer);
        checkErrors();

        char[] previous = writer.storage();
        writer.close();
        writer.flush();
        writer.reset();
        writer.write(0x20ac);
        System.out.println("reset|" + (previous == writer.storage()) + "|" + writer.size()
                + "|" + writer.toString() + "|" + units(original.toCharArray()));
        writer.replace(new char[] {'x', 'y', 'z'}, 2);
        writer.writeTo(writer);
        System.out.println("self-copy|" + writer.toString() + "|" + writer.storage().length);
    }

    private static void checkCopy(Exposed source) throws IOException {
        StringWriter text = new StringWriter();
        source.writeTo(text);
        System.out.println("write-to|" + units(text.toString().toCharArray()));
        Writer throwing = new Writer() {
            @Override
            public void write(char[] input, int start, int count) throws IOException {
                System.out.println("target|" + (input == source.storage()) + "|" + start + "|" + count
                        + "|" + Thread.holdsLock(source));
                throw new IOException("callback failure");
            }

            @Override public void close() { }
            @Override public void flush() { }
        };
        try {
            source.writeTo(throwing);
        } catch (IOException expected) {
            System.out.println("write-to-failure|" + expected.getMessage() + "|" + Thread.holdsLock(source));
        }
        source.write(new char[0], 0, 0);
    }

    private static void checkErrors() throws IOException {
        Exposed writer = new Exposed(0);
        failure("negative", () -> new Exposed(-1), writer);
        failure("null-negative", () -> writer.write((char[]) null, -1, 0), writer);
        failure("null-chars", () -> writer.write((char[]) null, 0, 0), writer);
        failure("char-bounds", () -> writer.write(new char[1], 0, 3), writer);
        failure("string-start", () -> writer.write("abc", -1, 2), writer);
        failure("string-length", () -> writer.write("abc", 1, -1), writer);
        failure("null-string", () -> writer.write((String) null, 2, 6), writer);
        failure("null-target", () -> writer.writeTo(null), writer);
    }
}
