import java.io.*;

public class ByteOutputVirtualProbe {
    static class Destination extends OutputStream {
        final ByteArrayOutputStream source;

        Destination(ByteArrayOutputStream source) { this.source = source; }
        public void write(int b) { throw new AssertionError(); }
        public void write(byte[] b) {
            System.out.println("all " + b.length + "/" + Thread.holdsLock(source));
        }
        public void write(byte[] b, int off, int len) {
            System.out.println("range " + len + "/" + Thread.holdsLock(source));
        }
    }

    public static void main(String[] args) throws Exception {
        ByteArrayOutputStream source = new ByteArrayOutputStream();
        source.writeBytes(new byte[]{1, 2, 3});
        Destination dest = new Destination(source);
        Thread.startVirtualThread(() -> {
            try {
                source.writeTo(dest);
            } catch (IOException e) {
                throw new AssertionError(e);
            }
        }).join();
        source.writeTo(dest);
    }
}
