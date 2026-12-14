import java.io.*;
import java.util.Arrays;

public class PrintPacketsProbe {
    static class Sink extends OutputStream {
        final StringBuilder writes = new StringBuilder();
        int hash = 1;
        int flushes;
        boolean fail;

        public void write(int b) { throw new AssertionError(); }
        public void write(byte[] packet, int offset, int length) throws IOException {
            writes.append(length).append('/');
            if (fail) throw new IOException("failed");
            for (int i = offset; i < offset + length; i++) hash = 31 * hash + packet[i];
        }
        public void flush() { flushes++; }
    }

    static class Value {
        final String text;
        int calls;
        Value(String text) { this.text = text; }
        public String toString() { calls++; return text; }
    }

    static void run(String text, boolean auto, boolean fail) throws IOException {
        Sink sink = new Sink();
        sink.fail = fail;
        PrintStream stream = new PrintStream(sink, auto, "UTF-8");
        Value value = new Value(text);
        stream.println(value);
        boolean error = stream.checkError();
        System.out.println(value.calls + ":" + sink.writes + ":" + sink.hash + ":"
                + sink.flushes + ":" + error);
    }

    public static void main(String[] args) throws Exception {
        for (int n : new int[]{0, 7, 4096, 8191, 8192, 8193, 16384}) {
            char[] a = new char[n];
            Arrays.fill(a, 'x');
            run(new String(a), false, false);
            run(new String(a), true, false);
        }
        run("line\nend", true, false);
        run("😀", true, false);
        run("\ud800", true, false);
        run("\udc00", true, false);
        run("error", true, true);
        run(null, true, false);
    }
}
