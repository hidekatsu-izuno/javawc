import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Base64;

public class Base64StreamProbe {
    public static void main(String[] args) throws IOException {
        encode();
        decode();
        failures();
    }

    private static void encode() throws IOException {
        Sink sink = new Sink();
        OutputStream out = Base64.getMimeEncoder(4, ascii("!")).wrap(sink);
        out.write('a');
        out.flush();
        System.out.println("flushed=" + sink);
        out.write(ascii("_bcdefg_"), 1, 6);
        System.out.println("buffered=" + sink);
        out.close();
        out.close();
        out.flush();
        System.out.println("finished=" + sink);
        failure("closed scalar write", () -> out.write(1));
        failure("closed range write", () -> out.write(null, -1, 2));

        Sink url = new Sink();
        OutputStream unpadded = Base64.getUrlEncoder().withoutPadding().wrap(url);
        unpadded.write(new byte[] {(byte) 0xfb, (byte) 0xff});
        unpadded.close();
        System.out.println("unpadded=" + url);

        Sink output = new Sink();
        OutputStream checked = Base64.getEncoder().wrap(output);
        failure("invalid write range", () -> checked.write(new byte[2], -1, 2));
        failure("null output", () -> Base64.getEncoder().wrap(null));

        Sink broken = new Sink();
        OutputStream failing = Base64.getEncoder().wrap(broken);
        failing.write('a');
        broken.failWrite = true;
        try {
            failing.close();
        } catch (IOException error) {
            System.out.println("output error=" + (error == broken.failure));
        }
        failing.close();
        failure("closed after error", () -> failing.write('a'));
        System.out.println("failed finish=" + broken);

        Sink closeSink = new Sink();
        OutputStream close = Base64.getEncoder().wrap(closeSink);
        closeSink.failClose = true;
        try {
            close.close();
        } catch (IOException error) {
            System.out.println("output close error=" + (error == closeSink.failure));
        }
        close.close();
        System.out.println("output closes=" + closeSink.closed);
    }

    private static void decode() throws IOException {
        Source source = new Source("Y W#J\njZg==TAIL");
        InputStream in = Base64.getMimeDecoder().wrap(source);
        byte[] buffer = new byte[8];
        System.out.println("initial=" + in.available() + "|" + in.markSupported());
        System.out.println("first=" + in.read() + "|" + source.offset + "|" + in.available());
        System.out.println("second=" + in.read(buffer, 2, 1) + "|" + source.offset);
        System.out.println("last=" + in.read(buffer, 3, 2) + "|" + Arrays.toString(buffer)
                + "|" + in.read() + "|" + in.available());
        System.out.println("eof-zero=" + in.read(buffer, 0, 0) + "|" + source.read());
        in.close();
        in.close();
        System.out.println("input callbacks=" + source.readCalls + "|" + source.bulkCalls + "|" + source.closed);
        failure("closed read", () -> in.read());
        failure("closed available", () -> in.available());

        Source url = new Source("_-8");
        InputStream unpadded = Base64.getUrlDecoder().wrap(url);
        System.out.println("unpadded input=" + unpadded.read() + "|" + unpadded.read() + "|" + unpadded.read());
        unpadded.close();

        Source closeSource = new Source("Zg==");
        InputStream close = Base64.getDecoder().wrap(closeSource);
        closeSource.failClose = true;
        try {
            close.close();
        } catch (IOException error) {
            System.out.println("input close error=" + (error == closeSource.failure));
        }
        close.close();
        System.out.println("input closes=" + closeSource.closed);
        failure("null input", () -> Base64.getDecoder().wrap(null));
    }

    private static void failures() throws IOException {
        Base64.Decoder decoder = Base64.getDecoder();
        failure("invalid character", () -> decoder.wrap(new Source("AA?=")).read());
        failure("invalid padding", () -> decoder.wrap(new Source("Zg=")).read());
        failure("unexpected padding", () -> decoder.wrap(new Source("=Zg=")).read());
        failure("dangling digit", () -> decoder.wrap(new Source("Z")).read());
        failure("invalid read range", () -> decoder.wrap(new Source("Zg==")).read(new byte[2], -1, 2));

        Source source = new Source("QUJDREVG");
        source.failAt = 4;
        InputStream in = decoder.wrap(source);
        byte[] target = new byte[9];
        try {
            in.read(target, 1, 7);
        } catch (IOException error) {
            System.out.println("read error=" + (error == source.failure) + "|" + Arrays.toString(target));
        }
        source.failAt = -1;
        System.out.println("read resumed=" + in.read(target, 4, 3) + "|" + Arrays.toString(target));

        Source split = new Source("QUJD");
        split.failAt = 2;
        InputStream interrupted = decoder.wrap(split);
        try {
            interrupted.read();
        } catch (IOException error) {
            System.out.println("mid-unit error=" + (error == split.failure));
        }
        split.failAt = -1;
        System.out.println("mid-unit resumed=" + interrupted.read() + "|" + interrupted.read()
                + "|" + interrupted.read() + "|" + interrupted.read());
    }

    private static byte[] ascii(String text) {
        return text.getBytes(StandardCharsets.US_ASCII);
    }

    private interface IoAction {
        void run() throws IOException;
    }

    private static void failure(String label, IoAction action) {
        try {
            action.run();
            System.out.println(label + " accepted");
        } catch (IOException | RuntimeException error) {
            System.out.println(label + " " + error.getClass().getSimpleName() + "|" + error.getMessage());
        }
    }

    private static class Sink extends OutputStream {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        final IOException failure = new IOException("output");
        boolean failWrite;
        boolean failClose;
        int single;
        int whole;
        int bulk;
        int flushed;
        int closed;

        @Override
        public void write(int value) throws IOException {
            single++;
            if (failWrite) throw failure;
            bytes.write(value);
        }

        @Override
        public void write(byte[] data) throws IOException {
            whole++;
            if (failWrite) throw failure;
            bytes.write(data, 0, data.length);
        }

        @Override
        public void write(byte[] data, int offset, int length) throws IOException {
            bulk++;
            if (failWrite) throw failure;
            bytes.write(data, offset, length);
        }

        @Override
        public void flush() {
            flushed++;
        }

        @Override
        public void close() throws IOException {
            closed++;
            if (failClose) throw failure;
        }

        @Override
        public String toString() {
            return new String(bytes.toByteArray(), StandardCharsets.US_ASCII)
                    + "|" + single + ":" + whole + ":" + bulk + "|" + flushed + ":" + closed;
        }
    }

    private static class Source extends InputStream {
        final byte[] bytes;
        final IOException failure = new IOException("input");
        boolean failClose;
        int failAt = -1;
        int offset;
        int readCalls;
        int bulkCalls;
        int closed;

        Source(String text) {
            bytes = ascii(text);
        }

        @Override
        public int read() throws IOException {
            readCalls++;
            if (offset == failAt) throw failure;
            return offset == bytes.length ? -1 : bytes[offset++] & 255;
        }

        @Override
        public int read(byte[] b, int off, int len) throws IOException {
            bulkCalls++;
            return super.read(b, off, len);
        }

        @Override
        public int available() {
            return bytes.length - offset;
        }

        @Override
        public void close() throws IOException {
            closed++;
            if (failClose) throw failure;
        }
    }
}
