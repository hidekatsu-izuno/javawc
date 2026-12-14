import java.io.*;

public class WriterMonitorProbe {
    static Object monitor;
    static Writer owner;
    static boolean fail;

    static void check(String operation) throws IOException {
        System.out.println(operation + "=" + Thread.holdsLock(monitor) + "/" + Thread.holdsLock(owner));
        if (fail) throw new IOException("callback");
    }

    static class Sink extends Writer {
        Sink() {}
        Sink(Object lock) { super(lock); }
        public void write(char[] buf, int off, int len) throws IOException { check("chars"); }
        public void flush() throws IOException { check("flush"); }
        public void close() throws IOException { check("close"); }
    }

    static class Filter extends FilterWriter {
        Filter(Writer writer) { super(writer); }
    }

    static class Chars extends CharArrayWriter {
        Chars(Object monitor) { lock = monitor; }
    }

    static class Strings extends StringWriter {
        boolean usesBuffer() { return lock == getBuffer(); }
    }

    static class Pipe extends PipedWriter {
        boolean usesSelf() { return lock == this; }
    }

    static class Encoder extends OutputStreamWriter {
        Encoder(OutputStream out) throws IOException { super(out, "UTF-8"); }
    }

    static class Bytes extends OutputStream {
        public void write(int n) throws IOException { check("byte"); }
        public void write(byte[] b, int start, int count) throws IOException { check("bytes"); }
        public void flush() throws IOException { check("flush"); }
        public void close() throws IOException { check("close"); }
    }

    static void test(String label, Writer w, Object lock) throws Exception {
        owner = w;
        monitor = lock;
        System.out.println(label);
        w.write('a');
        w.write("bc", 1, 1);
        w.write("def".toCharArray());
        w.flush();
        if (w instanceof OutputStreamWriter) {
            String large = new String(new char[16384]);
            w.write(large, 0, large.length());
            w.flush();
        }
        fail = true;
        try { w.write("xyz".toCharArray()); w.flush(); }
        catch (IOException expected) { System.out.println(expected.getMessage()); }
        fail = false;
        System.out.println("after=" + Thread.holdsLock(lock) + "/" + Thread.holdsLock(w));
        w.close();
        synchronized (lock) {
            w.close();
            System.out.println("nested=" + Thread.holdsLock(lock));
        }
        System.out.println("closed=" + Thread.holdsLock(lock) + "/" + Thread.holdsLock(w));
    }

    public static void main(String[] args) throws Exception {
        System.out.println("strings=" + new Strings().usesBuffer());
        Pipe pipe = new Pipe();
        System.out.println("pipe=" + pipe.usesSelf());
        pipe.close();
        Object lock = new Object();
        test("base", new Sink(lock), lock);
        Sink sink = new Sink();
        test("filter", new Filter(sink), sink);
        test("buffer", new BufferedWriter(sink, 2), sink);
        test("print", new PrintWriter(sink), sink);
        CharArrayWriter chars = new CharArrayWriter();
        chars.write("abc");
        owner = chars;
        monitor = chars;
        chars.writeTo(sink);
        owner = new Chars(lock);
        monitor = lock;
        ((Chars) owner).writeTo(sink);
        Bytes bytes = new Bytes();
        test("encoder", new OutputStreamWriter(bytes, "UTF-8"), bytes);
        test("subclass", new Encoder(bytes), bytes);
    }
}
