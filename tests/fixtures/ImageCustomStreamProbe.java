import java.awt.image.BufferedImage;
import java.io.IOException;
import javax.imageio.ImageIO;
import javax.imageio.stream.ImageOutputStreamImpl;

public class ImageCustomStreamProbe {
    static final class Store extends ImageOutputStreamImpl {
        final byte[] bytes = new byte[4096];
        int size;
        int failAt = Integer.MAX_VALUE;
        boolean closed, failWrite, failFlush, unchecked, flushed;

        void checkWrite() throws IOException {
            if (failWrite) throw new IOException("write failed");
        }

        public void flush() throws IOException {
            flushed = true;
            if (failFlush) throw new IOException("flush failed");
            super.flush();
        }

        public int read() throws IOException {
            checkClosed();
            if (unchecked) throw new IllegalStateException("unchecked");
            if (streamPos >= failAt) throw new IOException("read failed");
            bitOffset = 0;
            return streamPos < size ? bytes[(int)streamPos++] & 255 : -1;
        }

        public int read(byte[] b, int off, int len) throws IOException {
            checkClosed();
            if (unchecked) throw new IllegalStateException("unchecked");
            if (streamPos >= failAt) throw new IOException("read failed");
            bitOffset = 0;
            if (len == 0) return 0;
            if (streamPos >= size) return -1;
            int n = Math.min(7, Math.min(len, size - (int)streamPos));
            System.arraycopy(bytes, (int)streamPos, b, off, n);
            streamPos += n;
            return n;
        }

        public void write(int b) throws IOException {
            checkWrite();
            flushBits();
            bytes[(int)streamPos++] = (byte)b;
            size = Math.max(size, (int)streamPos);
        }

        public void write(byte[] b, int off, int len) throws IOException {
            checkWrite();
            flushBits();
            System.arraycopy(b, off, bytes, (int)streamPos, len);
            streamPos += len;
            size = Math.max(size, (int)streamPos);
        }

        public void close() throws IOException {
            super.close();
            closed = true;
        }
    }

    public static void main(String[] args) throws IOException {
        Store sink = new Store();
        BufferedImage img = new BufferedImage(3, 2, BufferedImage.TYPE_INT_ARGB);
        img.setRGB(2, 1, 0x7f123456);
        System.out.println(ImageIO.write(img, "png", sink) + " " + sink.closed + " "
                + (sink.getFlushedPosition() == sink.size));
        Store input = new Store();
        input.write(sink.bytes, 0, sink.size);
        input.seek(0);
        System.out.println(ImageIO.read(input).getRGB(2, 1) + " " + input.closed);
        sink.close();

        Store unknown = new Store();
        unknown.write(new byte[]{15, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20});
        unknown.seek(1);
        unknown.mark();
        unknown.seek(2);
        unknown.setBitOffset(3);
        System.out.println(ImageIO.read(unknown) + " " + unknown.closed + " "
                + unknown.getStreamPosition() + " " + unknown.getBitOffset());
        unknown.reset();
        System.out.println(unknown.getStreamPosition());
        unknown.failAt = 1;
        System.out.println(ImageIO.read(unknown) + " " + unknown.closed + " " + unknown.getStreamPosition());
        unknown.unchecked = true;
        try { ImageIO.read(unknown); throw new AssertionError(); }
        catch (IllegalStateException expected) { System.out.println("unchecked " + unknown.closed); }
        unknown.close();

        for (int mask = 1; mask <= 3; mask++) {
            Store failing = new Store();
            failing.failWrite = (mask & 1) != 0;
            failing.failFlush = (mask & 2) != 0;
            try { ImageIO.write(img, "png", failing); throw new AssertionError(); }
            catch (IOException expected) {
                System.out.println(expected.getClass().getSimpleName() + " " + expected.getMessage()
                        + " " + failing.flushed + " " + failing.closed);
            }
            failing.close();
        }

        Store broken = new Store();
        broken.write(sink.bytes, 0, 16);
        broken.seek(0);
        try { ImageIO.read(broken); throw new AssertionError(); }
        catch (IOException expected) { System.out.println("broken " + broken.closed); }

        Store interrupted = new Store();
        interrupted.write(sink.bytes, 0, sink.size);
        interrupted.seek(0);
        interrupted.failAt = 22;
        try { ImageIO.read(interrupted); throw new AssertionError(); }
        catch (IOException expected) { System.out.println("interrupted " + interrupted.closed); }
    }
}
