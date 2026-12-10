import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.zip.CRC32;
import java.util.zip.Checksum;
import java.util.zip.Deflater;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.GZIPOutputStream;

public class GzipOutputStreamProbe {
    private static class Sink extends ByteArrayOutputStream {
        int flushes;
        int closes;
        public void flush() { flushes++; }
        public void close() { closes++; }
    }

    private static final class Gzip extends GZIPOutputStream {
        Gzip(OutputStream out, int size, boolean sync) throws IOException {
            super(out, size, sync);
        }

        long checksum() { return crc.getValue(); }
        int size() { return buf.length; }
    }

    private static final class FailingSink extends OutputStream {
        int closes;
        public void write(int value) {}
        public void close() throws IOException {
            closes++;
            throw new IOException("close");
        }
    }

    private static final class FailedGzip extends GZIPOutputStream {
        FailedGzip(OutputStream out) throws IOException { super(out); }
        public void finish() throws IOException { throw new IOException("finish"); }
    }

    private static void fieldTests() {
        CRC32 crc = new CRC32();
        ByteBuffer data = ByteBuffer.allocateDirect(8);
        data.put(new byte[] {0, 50, 51, 52, 53, 54, 0, 0});
        data.position(1).limit(6);
        ByteBuffer window = data.asReadOnlyBuffer();
        crc.update(49);
        crc.update(window);
        Checksum checksum = crc;
        checksum.update(new byte[] {0, 55, 56, 57, 0}, 1, 3);
        System.out.println("crc=" + checksum.getValue() + "," + window.position() + "," + data.position());
        checksum.reset();
        System.out.println("reset=" + checksum.getValue());
        try {
            crc.update(new byte[2], -1, 2);
        } catch (RuntimeException e) {
            System.out.println("crc-range=" + e.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) throws IOException {
        fieldTests();
        Sink sink = new Sink();
        Gzip gzip = new Gzip(sink, 11, true);
        byte[] header = sink.toByteArray();
        System.out.println("header=" + header.length + "," + (header[0] & 255) + "," +
            (header[1] & 255) + "," + (header[9] & 255) + "," + gzip.size());
        gzip.write(49);
        gzip.write(new byte[] {0, 50, 51, 52, 53, 54, 0}, 1, 5);
        gzip.flush();
        System.out.println("flush=" + (sink.size() > 10) + "," + sink.flushes);
        gzip.write(new byte[] {55, 56, 57});
        gzip.finish();
        int finished = sink.size();
        gzip.finish();
        System.out.println("finished=" + (finished == sink.size()) + "," + gzip.checksum() + "," + sink.closes);
        try {
            gzip.write(64);
        } catch (IOException e) {
            System.out.println("after-finish=" + e.getMessage());
        }
        gzip.close();
        gzip.close();
        System.out.println("closed=" + sink.closes);
        Files.write(Paths.get(args[0], "stream.gz"), sink.toByteArray());

        Deflater userOwned = new Deflater(1);
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        DeflaterOutputStream deflate = new DeflaterOutputStream(data, userOwned, 4, true);
        deflate.write(new byte[] {10, 20, 30, 40, 50, 60});
        deflate.close();
        userOwned.reset();
        System.out.println("retained=" + userOwned.needsInput());
        userOwned.end();
        Files.write(Paths.get(args[0], "stream.zlib"), data.toByteArray());

        FailingSink failing = new FailingSink();
        FailedGzip failed = new FailedGzip(failing);
        for (int i = 0; i < 2; i++) {
            try {
                failed.close();
                System.out.println("close-exception=none");
            } catch (IOException e) {
                Throwable[] suppressed = e.getSuppressed();
                System.out.println("close-exception=" + e.getMessage() + "," + failing.closes + "," +
                    (suppressed.length == 0 ? "none" : suppressed[0].getMessage()));
            }
        }
    }
}
