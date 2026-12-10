import java.io.PrintWriter;
import java.io.StringWriter;
import java.io.Writer;

public class StringWriterProbe {
    public static void main(String[] args) throws Exception {
        StringWriter writer = new StringWriter(3);
        StringBuffer buffer = writer.getBuffer();
        System.out.println("buffer=" + (buffer == writer.getBuffer()) + "/" + buffer.capacity());
        writer.write('a');
        buffer.append('b');
        writer.write(new char[] {'x', 'c', 'd'}, 1, 2);
        String old = writer.toString();
        buffer.setLength(2);
        writer.write("abcd", 1, 2);
        writer.append((CharSequence) null, 1, 3);
        writer.append('!');
        System.out.println("shared=" + old + "/" + writer + "/" + buffer);

        PrintWriter printer = new PrintWriter(writer);
        printer.print("-print");
        printer.close();
        writer.close();
        writer.flush();
        writer.write(0x1003f);
        buffer.appendCodePoint(0x1f603);
        System.out.println("closed=" + writer + "/" + (writer.getBuffer() == buffer));
        System.out.println("capacity=" + new StringWriter().getBuffer().capacity()
                + "/" + new StringWriter(0).getBuffer().capacity());

        HookWriter hooks = new HookWriter();
        Writer asWriter = hooks;
        Appendable asAppendable = hooks;
        asWriter.write(new char[] {'a', 'b'});
        System.out.println("bridges=" + (asWriter.append('c') == hooks) + "/"
                + (asAppendable.append("xyz", 1, 3) == hooks) + "/" + hooks);

        StringWriter errors = new StringWriter();
        errors.write((String) null);
        attempt("nullRange", () -> errors.write((String) null, 1, 2));
        attempt("textRange", () -> errors.write("abc", 1, -2));
        attempt("textOverflow", () -> errors.write("abc", 1, Integer.MAX_VALUE));
        attempt("nullChars", () -> errors.write((char[]) null, -1, 2));
        attempt("charRange", () -> errors.write(new char[4], 1, 5));
        attempt("negativeCapacity", () -> new StringWriter(-1));
        System.out.println("afterErrors=" + errors);
    }

    private static void attempt(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + "=success");
        } catch (RuntimeException expected) {
            System.out.println(label + "=" + expected.getClass().getSimpleName()
                    + "/" + expected.getMessage());
        }
    }

    private static class HookWriter extends StringWriter {
        @Override
        public void write(char[] characters, int from, int count) {
            getBuffer().append('[').append(characters, from, count).append(']');
        }

        @Override
        public void write(int character) {
            getBuffer().append('<').append((char) character).append('>');
        }

        @Override
        public StringWriter append(CharSequence sequence) {
            getBuffer().append('{');
            super.append(sequence);
            getBuffer().append('}');
            return this;
        }
    }
}
