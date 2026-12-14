import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.net.URLConnection;

public class FlashPixProbe {
    static byte[] compound(boolean little, int sector) {
        byte[] bytes = new byte[1120];
        int[] signature = {208, 207, 17, 224, 161, 177, 26, 225};
        for (int i = 0; i < signature.length; i++) bytes[i] = (byte) signature[i];
        bytes[little ? 28 : 29] = (byte) 254;
        bytes[little ? 29 : 28] = (byte) 255;
        bytes[little ? 30 : 31] = 9;
        bytes[little ? 48 : 51] = (byte) sector;
        int[] id = little
            ? new int[]{0, 17, 97, 86, 84, 193, 206, 17}
            : new int[]{86, 97, 42, 0, 193, 84, 17, 206};
        int[] tail = {133, 83, 0, 170, 0, 161, 249, 91};
        int offset = 592 + sector * 512;
        for (int i = 0; i < 8; i++) {
            bytes[offset + i] = (byte) id[i];
            bytes[offset + 8 + i] = (byte) tail[i];
        }
        return bytes;
    }

    static class Probe extends InputStream {
        final ByteArrayInputStream source;
        final int mode;
        Probe(byte[] bytes, int size, int mode) {
            byte[] padded = new byte[size + 3];
            System.arraycopy(bytes, 0, padded, 3, size);
            source = new ByteArrayInputStream(padded, 3, size);
            this.mode = mode;
        }
        public boolean markSupported() { return mode != 4; }
        public void mark(int n) { System.out.print("m" + n + " "); source.mark(n); }
        public void reset() { System.out.print("r "); source.reset(); }
        public int read() { return source.read(); }
        public int read(byte[] b, int off, int len) {
            return source.read(b, off, mode == 3 ? 1 : len);
        }
        public long skip(long n) {
            return mode == 1 ? 0 : source.skip(mode == 2 ? Math.min(3L, n) : n);
        }
    }

    static void check(byte[] data, int size, int mode) throws Exception {
        Probe stream = new Probe(data, size, mode);
        String type = URLConnection.guessContentTypeFromStream(stream);
        System.out.println(type + " " + stream.source.available() + " " + stream.read());
    }

    public static void main(String[] args) throws Exception {
        byte[] data = compound(true, 1);
        for (int mode = 0; mode <= 4; mode++) check(data, data.length, mode);
        check(compound(false, 1), 1120, 0);
        check(compound(true, 0), 608, 0);
        for (int size : new int[]{7, 8, 27, 29, 31, 46, 51, 1103, 1119})
            check(data, size, 0);
        data[1119] = 0;
        check(data, data.length, 0);
        data[51] = -1;
        check(data, data.length, 0);
        data[0] = 0;
        check(data, data.length, 0);
    }
}
