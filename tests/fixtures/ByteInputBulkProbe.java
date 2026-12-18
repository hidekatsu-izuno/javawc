import java.io.*;
import java.util.Arrays;

public class ByteInputBulkProbe {
    static class Source extends ByteArrayInputStream {
        int reads;
        Source(byte[] data, int n) { super(data, 2, n); }
        public int read(byte[] b, int off, int len) {
            reads++;
            return super.read(b, off, Math.min(1, len));
        }
    }

    static class Sink extends OutputStream {
        final Source input;
        final byte[] original;
        final int failAt;
        byte[] previous;
        int writes;
        Sink(Source input, byte[] original, int failAt) {
            this.input = input;
            this.original = original;
            this.failAt = failAt;
        }
        public void write(int ignored) { throw new AssertionError(); }
        public void write(byte[] b, int off, int len) throws IOException {
            System.out.println("write " + off + "/" + len + "/" + b.length + "/"
                    + (b == original) + "/" + (b == previous) + "/" + input.available());
            previous = b;
            if (++writes == failAt) throw new IOException("failed");
            if (len > 0) b[off] = 33;
        }
    }

    static void transfer(int length, int failAt) throws Exception {
        byte[] data = new byte[length + 4];
        Source input = new Source(data, length);
        InputStream stream = input;
        try {
            System.out.println(stream.transferTo(new Sink(input, data, failAt)));
        } catch (IOException e) { System.out.println(e); }
        System.out.println(input.reads + "/" + stream.available() + "/" + data[2]);
        ByteArrayOutputStream retry = new ByteArrayOutputStream();
        System.out.println(stream.transferTo(retry) + "/" + retry.size());
        stream.reset();
        try { System.out.println(stream.transferTo(null)); }
        catch (NullPointerException e) { System.out.println("null " + input.available()); }
    }

    public static void main(String[] args) throws Exception {
        byte[] data = {1, 2, 3, 4, 5, 6};
        Source source = new Source(data, 3);
        byte[] target = new byte[5];
        System.out.println(source.readNBytes(target, 1, 3) + "/" + Arrays.toString(target));
        source.mark(3);
        byte[] result = source.readAllBytes();
        System.out.println(Arrays.toString(result) + "/" + source.reads);
        result[0] = 99;
        System.out.println(source.readNBytes(target, 2, 1) + "/" + source.reads);
        System.out.println(source.readAllBytes().length);
        source.close();
        source.reset();
        System.out.println(Arrays.toString(source.readAllBytes()) + "/" + source.reads);
        try { new ByteArrayInputStream(data, 9, 2).readAllBytes(); }
        catch (IllegalArgumentException e) { System.out.println(e); }
        transfer(0, 0);
        transfer(4, 1);
        transfer(131072, 0);
        transfer(131073, 2);
        transfer(262147, 0);
        ByteArrayInputStream bytes = new ByteArrayInputStream(data, 2, 3);
        bytes.transferTo(new ByteArrayOutputStream() {
            public void write(byte[] b, int off, int len) { b[off] = 44; }
        });
        System.out.println(Arrays.toString(data));
    }
}
