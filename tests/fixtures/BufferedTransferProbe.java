import java.io.*;

public class BufferedTransferProbe {
    static class Source extends BufferedReadProbe.Source {
        int transfers;
        boolean overflow;
        public long transferTo(OutputStream out) throws IOException {
            transfers++;
            if (overflow) throw new ArithmeticException();
            out.write(data, pos, available());
            pos = data.length;
            return Long.MAX_VALUE;
        }
    }
    static class Sink extends ByteArrayOutputStream {
        String calls = "";
        boolean reject;
        public void write(byte[] b) throws IOException {
            calls += "array" + b.length;
            if (reject) {
                b[0] = 99;
                throw new IOException("reject");
            }
            super.write(b);
        }
        public void write(byte[] b, int off, int len) {
            calls += "slice" + off + "/" + len;
            super.write(b, off, len);
        }
    }
    static class Derived extends BufferedInputStream {
        int reads;
        Derived(Source source) { super(source, 4); }
        public int read(byte[] b, int off, int len) throws IOException {
            reads++;
            return super.read(b, off, len);
        }
    }
    public static void main(String[] args) throws Exception {
        BufferedReadProbe.main(args);
        Source source = new Source();
        BufferedInputStream in = new BufferedInputStream(source, 4);
        in.read();
        Sink sink = new Sink();
        System.out.println(in.transferTo(sink) + "/" + sink.calls + "/" + source.transfers);
        System.out.println(sink.size() + "/" + sink.toByteArray()[0] + "/" + in.read());

        source = new Source();
        in = new BufferedInputStream(source, 4);
        in.read();
        sink = new Sink();
        sink.reject = true;
        try {
            System.out.println("accepted/" + in.transferTo(sink));
        } catch (IOException ex) {
            System.out.println(ex.getMessage() + "/" + in.read() + "/" + source.transfers);
        }

        source = new Source();
        in = new BufferedInputStream(source, 4);
        in.mark(20);
        in.read();
        ByteArrayOutputStream trusted = new ByteArrayOutputStream();
        System.out.println("marked/" + in.transferTo(trusted) + "/" + source.transfers);
        in.reset();
        System.out.println(in.read() + "/" + trusted.size());
        source = new Source();
        Derived derived = new Derived(source);
        System.out.println("derived/" + derived.transferTo(trusted) + "/" + derived.reads + "/" + source.transfers);

        source = new Source();
        source.overflow = true;
        in = new BufferedInputStream(source, 4);
        in.read();
        trusted.reset();
        System.out.println("overflow/" + in.transferTo(trusted) + "/" + trusted.size());
        source = new Source();
        PushbackInputStream pushed = new PushbackInputStream(source);
        pushed.unread(42);
        trusted.reset();
        System.out.println("pushed/" + pushed.transferTo(trusted) + "/" + trusted.size() + "/" + source.transfers);
        in.close();
        try {
            in.transferTo(null);
        } catch (NullPointerException ex) {
            System.out.println("null/" + ex.getMessage());
        }
        try {
            in.transferTo(trusted);
        } catch (IOException ex) {
            System.out.println("closed/" + ex.getMessage());
        }
    }
}
