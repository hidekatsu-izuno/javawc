import java.io.PrintWriter;
import java.io.Writer;

public class PrintWriterDispatchProbe {
    static class Sink extends Writer {
        String log = "";
        void event(String text) {
            log += (Thread.holdsLock(this) ? "+" : "-") + text;
        }
        public void write(char[] src, int off, int len) {
            event("[" + new String(src, off, len) + "]");
        }
        public void write(String s, int off, int len) {
            event("[" + s.substring(off, off + len) + "]");
        }
        public void write(int c) { event("[" + (char)c + "]"); }
        public void flush() { event("F"); }
        public void close() { event("C"); }
    }

    static class Out extends PrintWriter {
        final Sink sink;
        Out(Sink sink) {
            super(sink, true);
            this.sink = sink;
        }
        public void print(String s) { sink.event("S"); super.print(s); }
        public void print(Object o) { sink.event("O"); super.print(o); }
        public void print(char[] c) { sink.event("A"); super.print(c); }
        public void print(int i) {
            sink.event("I");
            if (i < 0) throw new IllegalArgumentException();
            super.print(i);
        }
        public void println() { sink.event("N"); super.println(); }
    }

    public static void main(String[] args) {
        Sink sink = new Sink();
        PrintWriter out = new Out(sink);
        Object value = new Object() {
            public String toString() {
                sink.event("T");
                return "abc";
            }
        };
        out.println(value);
        out.print(value);
        out.println((Object)null);
        out.println((String)null);
        out.println(new char[] {'a', 'b'});
        out.println(7);
        out.println(9L);
        out.println(true);
        out.println('z');
        out.println(1.5);
        out.write('x');
        out.write("string");
        out.write("array".toCharArray());
        out.println();
        out.printf("%s", value);
        out.flush();
        try {
            out.println(-1);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            sink.event("caught");
        }
        out.close();
        out.println(10);
        System.out.println(sink.log);
        System.out.println(out.checkError() + "/" + Thread.holdsLock(sink));
    }
}
