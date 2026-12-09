import java.io.BufferedWriter;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.io.Writer;

public final class PrintWriterProbe {
    private static class Output extends OutputStream {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        int flushes;
        int closes;

        public void write(int data) { bytes.write(data); }
        public void flush() { flushes++; }
        public void close() { closes++; }
    }

    private static class FailingWriter extends Writer {
        boolean unchecked;

        public void write(char[] chars, int offset, int length) throws IOException {
            if (unchecked) throw new IllegalStateException("unchecked write");
            throw new IOException("checked write");
        }

        public void flush() {}
        public void close() {}
    }

    private static class ResettablePrintWriter extends PrintWriter {
        ResettablePrintWriter(Writer target) { super(target); }
        void reset() { clearError(); }
    }

    private static class FailingOutput extends OutputStream {
        int closes;

        public void write(int value) throws IOException { throw new IOException("failed output"); }
        public void close() throws IOException {
            closes++;
            throw new IOException("failed close");
        }
    }

    public static void main(String[] args) throws Exception {
        Output output = new Output();
        PrintWriter print = new PrintWriter(output, true);
        print.print("first\n");
        System.out.println(output.bytes.size());
        System.out.println(output.flushes);
        print.println("two");
        System.out.println(output.flushes);
        print.write("abcdef", 2, 3);
        print.write(new char[] {'x', 'Y', 'Z', 'x'}, 1, 2);
        print.append((CharSequence) null, 1, 3).append('!').append("end");
        print.println();
        print.println((String) null);
        print.print((Object) null);
        System.out.println(print.checkError());
        print.close();
        print.close();
        print.write('Q');
        System.out.println(output.closes);
        System.out.println(output.bytes.toString("UTF-8"));

        StringWriter text = new StringWriter();
        BufferedWriter buffer = new BufferedWriter(text, 3);
        buffer.write(new char[] {'a', 'b'});
        System.out.println(text.toString().length());
        buffer.write(new char[] {'c', 'd'});
        System.out.println(text.toString());
        buffer.write("EF");
        buffer.close();
        System.out.println(text.toString());
        try {
            buffer.write('x');
        } catch (IOException error) {
            System.out.println(error.getMessage());
        }

        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        OutputStreamWriter utf8 = new OutputStreamWriter(bytes, "UTF-8");
        System.out.println(utf8.getEncoding());
        utf8.write('\ud83d');
        utf8.flush();
        System.out.println(bytes.size());
        utf8.write('\ude42');
        utf8.write('\ud800');
        utf8.close();
        System.out.println(bytes.toString("UTF-8"));
        System.out.println(utf8.getEncoding());

        bytes = new ByteArrayOutputStream();
        OutputStreamWriter utf16 = new OutputStreamWriter(bytes, "UTF-16");
        System.out.println(utf16.getEncoding());
        utf16.write('A');
        utf16.flush();
        utf16.write('\u03b2');
        utf16.close();
        System.out.println(bytes.size());
        System.out.println(bytes.toString("UTF-16"));

        FailingWriter failing = new FailingWriter();
        ResettablePrintWriter wrapping = new ResettablePrintWriter(failing);
        wrapping.write('a');
        System.out.println(wrapping.checkError());
        wrapping.reset();
        System.out.println(wrapping.checkError());
        failing.unchecked = true;
        try {
            wrapping.println("failure");
        } catch (IllegalStateException error) {
            System.out.println(error.getMessage());
        }
        try {
            new OutputStreamWriter(new ByteArrayOutputStream(), "does-not-exist");
        } catch (IOException expected) {
            System.out.println("unsupported encoding");
        }

        FailingOutput failed = new FailingOutput();
        OutputStreamWriter closing = new OutputStreamWriter(failed);
        closing.write('x');
        try {
            closing.close();
        } catch (IOException error) {
            System.out.println(error.getMessage());
            for (Throwable suppressed : error.getSuppressed()) {
                System.out.println(suppressed.getMessage());
            }
        }
        try {
            closing.close();
        } catch (IOException error) {
            System.out.println(error.getMessage());
        }
        System.out.println(failed.closes);
        System.out.println(closing.getEncoding());

        char[] large = new char[20007];
        for (int index = 0; index < large.length; index++) {
            large[index] = index % 3 == 0 ? 'é' : 'x';
        }
        bytes = new ByteArrayOutputStream();
        OutputStreamWriter many = new OutputStreamWriter(bytes, "UTF-8");
        many.write(large, 0, large.length);
        System.out.println(bytes.size());
        many.flush();
        System.out.println(bytes.size());
        many.close();
    }
}
