import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.zip.CRC32;
import java.util.zip.DeflaterOutputStream;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import java.util.zip.Inflater;
import java.util.zip.InflaterInputStream;

public final class GzipInputStreamProbe {
    private static byte[] compress(byte[] bytes, boolean gzip) throws IOException {
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        try (DeflaterOutputStream output = gzip ? new GZIPOutputStream(sink) : new DeflaterOutputStream(sink)) {
            output.write(bytes);
        }
        return sink.toByteArray();
    }

    private static byte[] optionalHeader(byte[] input) throws IOException {
        ByteArrayOutputStream result = new ByteArrayOutputStream();
        byte[] header = Arrays.copyOf(input, 10);
        header[3] = 30;
        result.write(header);
        result.write(new byte[] {3, 0, 42, 43, 44});
        result.write(new byte[] {'x', 0, 'y', 'z', 0});
        CRC32 crc = new CRC32();
        crc.update(result.toByteArray());
        result.write((int) crc.getValue());
        result.write((int) (crc.getValue() >> 8));
        result.write(input, 10, input.length - 10);
        return result.toByteArray();
    }

    private static String consume(InputStream source) throws IOException {
        try (InputStream input = source) {
            byte[] chunk = new byte[5];
            int last;
            ByteArrayOutputStream result = new ByteArrayOutputStream();
            while ((last = input.read(chunk, 2, 2)) >= 0) {
                result.write(chunk, 2, last);
            }
            return Arrays.toString(result.toByteArray()) + ":" + input.available();
        }
    }

    private static void reject(byte[] input) {
        try {
            consume(new GZIPInputStream(new ByteArrayInputStream(input), 3));
            throw new AssertionError("expected invalid GZIP data");
        } catch (IOException expected) {
            System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
    }

    public static void main(String[] args) throws IOException {
        byte[] content = {1, 3, 5, 7, 9};
        byte[] gzip = compress(content, true);
        byte[] zlib = compress(content, false);
        System.out.println(consume(new GZIPInputStream(new ByteArrayInputStream(gzip), 1)));
        System.out.println(consume(new GZIPInputStream(new ByteArrayInputStream(optionalHeader(gzip)), 3)));
        System.out.println(consume(new InflaterInputStream(new ByteArrayInputStream(zlib))));
        Inflater supplied = new Inflater();
        try (InflaterInputStream input = new InflaterInputStream(new ByteArrayInputStream(zlib), supplied, 2)) {
            System.out.println(input.skip(3) + ":" + input.read() + ":" + input.read() + ":" + input.read());
        }
        supplied.reset();
        supplied.end();
        byte[] concatenated = Arrays.copyOf(gzip, gzip.length * 2);
        System.arraycopy(gzip, 0, concatenated, gzip.length, gzip.length);
        System.out.println(consume(new GZIPInputStream(new ByteArrayInputStream(concatenated), 512)));
        InputStream hiddenLength = new ByteArrayInputStream(concatenated) {
            @Override public int available() { return 0; }
        };
        System.out.println(consume(new GZIPInputStream(hiddenLength, 1)));
        byte[] wrong = gzip.clone();
        wrong[0] = 0;
        reject(wrong);
        wrong = gzip.clone();
        wrong[2] = 1;
        reject(wrong);
        wrong = optionalHeader(gzip);
        wrong[20] ^= 1;
        reject(wrong);
        wrong = gzip.clone();
        wrong[wrong.length - 8] ^= 1;
        reject(wrong);
        reject(Arrays.copyOf(gzip, 3));
        reject(Arrays.copyOf(gzip, gzip.length - 2));
        GZIPInputStream closed = new GZIPInputStream(new ByteArrayInputStream(gzip));
        closed.close();
        try {
            closed.read(new byte[0]);
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
