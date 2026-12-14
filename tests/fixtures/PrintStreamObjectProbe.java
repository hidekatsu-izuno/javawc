import java.io.*;

public class PrintStreamObjectProbe {
    static String log = "";
    static class Value {
        final PrintStream stream;
        Value(PrintStream stream) { this.stream = stream; }
        public String toString() {
            log += "T" + Thread.holdsLock(stream);
            return "abc";
        }
    }

    static class Derived extends PrintStream {
        Derived(OutputStream out) throws IOException { super(out, true, "UTF-8"); }
        public void print(String s) {
            log += "P" + Thread.holdsLock(this);
            super.print(s);
        }
        public void println(String s) {
            log += "unexpected-line";
            super.println(s);
        }
        public void println() {
            log += "unexpected-empty";
            super.println();
        }
        public void write(byte[] data, int off, int len) {
            if (!Thread.holdsLock(this)) throw new AssertionError();
            super.write(data, off, len);
        }
    }

    static void exercise(PrintStream stream, ByteArrayOutputStream bytes) throws Exception {
        Value value = new Value(stream);
        stream.print(value);
        stream.println(value);
        stream.println((Object)null);
        stream.println(5);
        stream.println(new char[]{'a','b'});
        stream.close();
        stream.println(value);
        System.out.println(log);
        System.out.println(stream.checkError() + "/" + Thread.holdsLock(stream));
        System.out.println(bytes.toString("UTF-8"));
        log = "";
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PrintStream original = new PrintStream(bytes, true, "UTF-8");
        System.setProperty("line.separator", "changed");
        exercise(original, bytes);
        bytes.reset();
        exercise(new Derived(bytes), bytes);
        System.out.println(new Value(System.out));
        System.out.println(log);
    }
}
