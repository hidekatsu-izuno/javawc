import java.io.IOException;
import java.io.InterruptedIOException;
import java.io.PrintWriter;
import java.io.Writer;
import java.util.Formattable;
import java.util.Formatter;
import java.util.Locale;
import java.util.UnknownFormatConversionException;

public class PrintWriterFormatProbe {
    private static final class Sink extends Writer {
        final StringBuilder text = new StringBuilder();
        int flushes;
        int writeFailure;
        int flushFailure;

        private void check(int mode) throws IOException {
            if (mode == 1) throw new IOException("ordinary I/O");
            if (mode == 2) throw new InterruptedIOException("interrupted I/O");
            if (mode == 3) throw new IllegalStateException("unchecked");
        }

        @Override public void write(char[] chars, int offset, int length) throws IOException {
            int failure = writeFailure;
            writeFailure = 0;
            check(failure);
            text.append(chars, offset, length);
        }

        @Override public void flush() throws IOException {
            flushes++;
            int failure = flushFailure;
            flushFailure = 0;
            check(failure);
        }

        @Override public void close() {}
    }

    private static final class AliasWriter extends PrintWriter {
        int aliasCalls;
        int overrideFlushes;

        AliasWriter(Writer sink) {
            super(sink, true);
        }

        @Override public PrintWriter format(String format, Object... values) {
            aliasCalls++;
            return super.format(format, values);
        }

        @Override public void flush() {
            overrideFlushes++;
            super.flush();
        }
    }

    private static final class Callback implements Formattable {
        final PrintWriter printer;
        Formatter last;
        int calls;

        Callback(PrintWriter printer) {
            this.printer = printer;
        }

        @Override public void formatTo(Formatter formatter, int flags, int width, int precision) {
            System.out.println("callback:" + (++calls) + ":" + (formatter.out() == printer)
                    + ":" + (formatter == last) + ":" + width);
            last = formatter;
            formatter.format("callback");
        }
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.FRANCE);
        Locale.setDefault(Locale.Category.FORMAT, Locale.US);
        Sink sink = new Sink();
        AliasWriter writer = new AliasWriter(sink);
        System.out.println("alias:" + (writer.printf("%.1f/%03d", 1.5, 7) == writer) + ":" + writer.aliasCalls);
        writer.format(Locale.US, " %.1f", 2.5);
        writer.printf((Locale) null, " %.1f", 3.5);
        System.out.println(sink.text + ":" + sink.flushes + ":" + writer.overrideFlushes);
        try {
            writer.format("%q", 1);
        } catch (UnknownFormatConversionException expected) {
            System.out.println("invalid:" + expected.getConversion() + ":" + sink.flushes);
        }

        Callback callback = new Callback(writer);
        writer.format(Locale.US, "%9s", callback);
        writer.format(Locale.US, "%9s", callback);
        writer.format(Locale.FRANCE, "%9s", callback);
        System.out.println("reuse text:" + sink.text);

        sink.flushFailure = 2;
        writer.format("flush");
        System.out.println("flush interrupt:" + Thread.interrupted() + ":" + writer.checkError());
        sink.writeFailure = 2;
        writer.format("write");
        System.out.println("write interrupt:" + Thread.interrupted() + ":" + writer.checkError());
        sink.writeFailure = 3;
        try {
            writer.format("unchecked");
        } catch (IllegalStateException expected) {
            System.out.println("runtime:" + expected.getMessage());
        }
        sink.writeFailure = 1;
        writer.format("checked");
        System.out.println("write error:" + writer.checkError());
        writer.close();
        System.out.println("closed:" + (writer.format("%q") == writer) + ":" + writer.checkError());

        Sink plainSink = new Sink();
        PrintWriter plain = new PrintWriter(plainSink);
        plain.format("no flush");
        System.out.println("plain:" + plainSink.text + ":" + plainSink.flushes);
    }
}
