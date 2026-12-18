import java.io.*;
import java.net.*;

public class CustomSocketStreamProbe {
    static class Impl extends CustomSocketProbe.Impl {
        final InputStream input = new InputStream() {
            int remaining = 2;
            public int read() { return 1; }
            public int read(byte[] b, int off, int len) {
                if (len == 0) return 0;
                if (remaining-- == 0) return -1;
                b[off] = (byte) 254;
                return 1;
            }
            public int available() { return 9; }
            public boolean markSupported() { return true; }
            public void close() { System.out.println("input.close"); }
        };
        final OutputStream output = new OutputStream() {
            public void write(int b) { System.out.println("single " + b); }
            public void write(byte[] b, int off, int len) { System.out.println("bulk " + b[off]); }
            public void flush() { System.out.println("flush"); }
            public void close() { System.out.println("output.close"); }
        };
        protected InputStream getInputStream() { System.out.println("input"); return input; }
        protected OutputStream getOutputStream() { System.out.println("output"); return output; }
    }
    static Socket connect(Impl impl) throws Exception {
        Socket s = new CustomSocketProbe.Client(impl);
        s.connect(new InetSocketAddress(InetAddress.getByName("127.0.0.1"), 4444));
        return s;
    }
    public static void main(String[] args) throws Exception {
        Impl impl = new Impl();
        Socket s = connect(impl);
        InputStream in = s.getInputStream();
        OutputStream out = s.getOutputStream();
        System.out.println((in == impl.input) + "/" + (out == impl.output));
        System.out.println((in == s.getInputStream()) + "/" + (out == s.getOutputStream()));
        System.out.println(in.available() + "/" + in.markSupported() + "/" + in.read());
        byte[] b = new byte[3];
        System.out.println(in.read(b, 1, 2));
        System.out.println(in.read(b, 0, 0) + "/" + in.read());
        out.write(255);
        out.write(b, 1, 2);
        out.flush();
        in.close();
        System.out.println(s.isClosed());
        s.close();
        s = connect(new Impl());
        s.getOutputStream().close();
        System.out.println(s.isClosed());
        s.close();
    }
}
