import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.IOError;
import java.io.InputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;

public class StandardIoProbe {
    static final class Intermittent extends InputStream {
        private int step;

        public int read() throws IOException {
            throw new AssertionError("expected bulk input");
        }

        public int read(byte[] bytes, int offset, int count) throws IOException {
            if (step++ == 1) throw new IOException("retry");
            if (step > 3) return -1;
            byte[] data = (step == 1 ? "partial" : "recovered\r\nlast").getBytes(StandardCharsets.UTF_8);
            System.arraycopy(data, 0, bytes, offset, data.length);
            return data.length;
        }
    }

    static final class Output extends PrintStream {
        final StringBuilder calls = new StringBuilder();

        Output(PrintStream sink) { super(sink); }

        @Override public void print(Object value) { calls.append("print=").append(value); }
        @Override public void flush() { calls.append(",flush"); }
        @Override public void println(Object value) { calls.append(",line=").append(value); }
        @Override public void println() { calls.append(",newline"); }
    }

    static void output() {
        PrintStream initial = System.out;
        Output capture = new Output(initial);
        System.setOut(capture);
        try {
            IO.print("prompt");
            IO.println(42);
            IO.println();
        } finally {
            System.setOut(initial);
        }
        IO.println(capture.calls.toString());
    }

    void main(String[] args) {
        output();
        if (args.length == 0) {
            System.setProperty("stdin.encoding", "bad name");
            System.setIn(new Intermittent());
            try {
                IO.readln("first> ");
            } catch (IOError failure) {
                IO.println(failure.getCause().toString());
            }
        } else if (args[0].equals("latin")) {
            System.setProperty("stdin.encoding", "ISO-8859-1");
            System.setIn(new ByteArrayInputStream("café\r\nété\rfin".getBytes(StandardCharsets.ISO_8859_1)));
        } else {
            System.setProperty("stdin.encoding", "bad name");
        }
        IO.println(IO.readln("next> "));
        System.setIn(new ByteArrayInputStream(new byte[0]));
        System.setProperty("stdin.encoding", "US-ASCII");
        String line;
        while ((line = IO.readln()) != null) {
            IO.print(line.length());
            IO.print(" ");
            IO.println(line);
        }
        IO.println(IO.readln());
    }
}
