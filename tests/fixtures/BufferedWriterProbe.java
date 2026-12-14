import java.io.*;

public class BufferedWriterProbe {
    static class Sink extends Writer {
        String log = "";
        boolean held = true;
        boolean fail = false;
        public void write(char[] buf, int off, int len) throws IOException {
            held &= Thread.holdsLock(this);
            if (fail) throw new IOException("write");
            log += "[" + off + ":" + len + ":" + new String(buf, off, len) + "]";
            // A Writer may retain or modify its argument. The original
            // immutable string must never be passed in as a char array.
            if (len > 0) buf[off] = '!';
        }
        public void flush() {
            held &= Thread.holdsLock(this);
            log += "F";
        }
        public void close() throws IOException {
            held &= Thread.holdsLock(this);
            if (fail) throw new IOException("close");
            log += "C";
        }
    }
    static class Derived extends BufferedWriter {
        int arrays;
        Derived(Writer out) { super(out, 3); }
        public void write(char[] b, int off, int len) throws IOException {
            arrays++;
            super.write(b, off, len);
        }
    }

    public static void main(String[] args) throws Exception {
        Sink sink = new Sink();
        Derived out = new Derived(sink);
        System.out.println(BufferedWriter.class.getDeclaredMethod("write", int.class)
                .getExceptionTypes()[0] == IOException.class);
        out.write('a');
        out.append('b');
        out.write(0x10063);
        System.out.println("full=" + sink.log);
        out.write('d');
        System.out.println("next=" + sink.log);
        String original = "0あいうえお1";
        out.write(original, 1, 5);
        System.out.println("string=" + sink.log + "/" + original + "/" + out.arrays);
        out.write("st");
        out.write("uvwx".toCharArray(), 1, 3);
        out.flush();
        System.out.println("array=" + sink.log + "/" + out.arrays);
        out.write("z", 0, -1);
        out.write("z", Integer.MAX_VALUE, 1);
        out.write((String)null, 3, 0);
        try {
            out.write("ABCDE", 0, 6);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException e) {
            System.out.println("partial=" + e.getClass().getSimpleName() + "/" + sink.log);
        }
        out.write("z");
        out.close();
        out.close();
        System.out.println("close=" + sink.log + "/" + sink.held + "/" + Thread.holdsLock(sink));
        try {
            out.write((String)null, 0, 1);
            throw new AssertionError();
        } catch (IOException e) {
            System.out.println("closed=" + e.getMessage());
        }
        try {
            new BufferedWriter(sink, 0);
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            System.out.println("invalid=" + e.getMessage());
        }
        sink = new Sink();
        out = new Derived(sink);
        sink.fail = true;
        out.write('A');
        try {
            out.close();
            throw new AssertionError();
        } catch (IOException e) {
            System.out.println("error=" + e.getMessage() + "/" + e.getSuppressed()[0].getMessage()
                    + "/" + sink.held + "/" + Thread.holdsLock(sink));
        }
        StringWriter strings = new StringWriter();
        BufferedWriter line = new BufferedWriter(strings, 2);
        line.write("a\uD83D\uDE03b");
        line.newLine();
        line.close();
        System.out.println("line=" + strings.toString().equals("a\uD83D\uDE03b" + System.lineSeparator()));
    }
}
