import java.io.*;
import java.security.*;
import java.util.Arrays;

public class DigestOutputStreamProbe {
    static final class Filter extends DigestOutputStream {
        Filter(OutputStream out, MessageDigest md) { super(out, md); }
        MessageDigest current() { return digest; }
    }
    static final class Sink extends OutputStream {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        boolean fail;
        public void write(int b) throws IOException {
            if (fail) throw new IOException("failed");
            bytes.write(b);
        }
    }
    public static void main(String[] args) throws Exception {
        Sink sink = new Sink();
        MessageDigest sha = MessageDigest.getInstance("SHA-256");
        MessageDigest other = MessageDigest.getInstance("SHA-512");
        try (Filter out = new Filter(sink, sha)) {
            System.out.println(out.current() == sha);
            out.write(0x1ff);
            out.write(new byte[]{0,1,2,3},1,2);
            out.on(false);
            out.write(new byte[]{4,5});
            out.on(true);
            out.setMessageDigest(other);
            System.out.println(out.getMessageDigest() == other);
            out.write(new byte[]{6,7});
            sink.fail = true;
            try {
                out.write(8);
                throw new AssertionError();
            } catch (IOException expected) {
                System.out.println(expected.getMessage());
            }
            System.out.println(out.toString().equals("[Digest Output Stream] " + other));
        }
        System.out.println(Arrays.toString(sink.bytes.toByteArray()));
        System.out.println(Arrays.toString(sha.digest()));
        System.out.println(Arrays.toString(other.digest()));
    }
}
