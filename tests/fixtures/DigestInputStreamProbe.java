import java.io.ByteArrayInputStream;
import java.io.FilterInputStream;
import java.io.InputStream;
import java.security.DigestInputStream;
import java.security.MessageDigest;
import java.util.Arrays;

public class DigestInputStreamProbe {
    static class Filter extends FilterInputStream {
        Filter(InputStream source) { super(source); }
        void replace(InputStream source) { in = source; }
        InputStream source() { return in; }
    }

    static class Digest extends DigestInputStream {
        int replacements;
        Digest(InputStream source, MessageDigest digest) { super(source, digest); }
        public void setMessageDigest(MessageDigest value) {
            replacements++;
            digest = value;
        }
    }

    static class Singles extends InputStream {
        int position;
        public int read() { return position < 5 ? position++ : -1; }
    }

    public static void main(String[] args) throws Exception {
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        byte[] source = {10, 20, 30, 40, 50, (byte) 200, 70};
        Digest stream = new Digest(new ByteArrayInputStream(source), hash);
        System.out.println(stream.replacements);
        System.out.println(stream.getMessageDigest() == hash);
        System.out.println(stream.available());
        System.out.println(stream.read());
        System.out.println(stream.skip(1));
        stream.on(false);
        System.out.println(stream.read());
        stream.on(true);
        byte[] buffer = new byte[4];
        System.out.println(stream.read(buffer, 1, 2));
        System.out.println(Arrays.toString(buffer));
        System.out.println(stream.markSupported());
        stream.mark(2);
        System.out.println(stream.read());
        stream.reset();
        System.out.println(stream.read(buffer));
        System.out.println(Arrays.toString(buffer));
        System.out.println(stream.read());
        System.out.println(Arrays.toString(hash.digest()));

        MessageDigest replacement = MessageDigest.getInstance("SHA-256");
        stream.setMessageDigest(replacement);
        System.out.println(stream.replacements);
        System.out.println(stream.getMessageDigest() == replacement);
        System.out.println(stream.toString().equals("[Digest Input Stream] " + replacement.toString()));
        stream.close();

        Filter filter = new Filter(new Singles());
        System.out.println(filter.skip(-1));
        System.out.println(filter.skip(2));
        System.out.println(filter.read());
        System.out.println(filter.skip(Long.MAX_VALUE));
        System.out.println(filter.read());
        ByteArrayInputStream newSource = new ByteArrayInputStream(new byte[]{17, 19});
        filter.replace(newSource);
        System.out.println(filter.source() == newSource);
        System.out.println(filter.read(buffer));
        System.out.println(Arrays.toString(buffer));
    }
}
