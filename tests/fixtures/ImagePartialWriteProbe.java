import java.awt.image.BufferedImage;
import java.io.IOException;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStreamImpl;

public class ImagePartialWriteProbe {
    static final class Sink extends ImageOutputStreamImpl {
        final int limit;
        final IOException failure = new IOException("partial");
        boolean flushed;
        long writtenEnd;
        int transfers;

        Sink(int limit) {
            this.limit = limit;
        }

        public int read() { return -1; }
        public int read(byte[] b, int off, int len) { return -1; }

        public void write(int b) throws IOException {
            if (streamPos >= limit) throw failure;
            streamPos++;
            writtenEnd = Math.max(writtenEnd, streamPos);
        }

        public void write(byte[] b, int off, int len) throws IOException {
            transfers++;
            for (int i = 0; i < len; i++) write(b[off + i]);
        }

        public void flush() throws IOException {
            flushed = true;
            super.flush();
        }
    }

    static void check(String format, int type, boolean direct, boolean bulkTiff) throws IOException {
        BufferedImage image = new BufferedImage(32, 32, type);
        for (int i = 0; i < 32; i++) image.setRGB(i, i, 0xffffffff);
        for (int limit : new int[]{0, 1, 8, 13, 18, 19, 20, 26, 27, 28, 29, 32, 36, 37, 40, 54, 60}) {
            Sink out = new Sink(limit);
            System.out.print(format + " " + type + " " + limit + " " + direct + " ");
            try {
                if (direct) {
                    ImageWriter writer = ImageIO.getImageWritersByFormatName(format).next();
                    try {
                        writer.setOutput(out);
                        writer.write(image);
                    } finally {
                        writer.dispose();
                    }
                } else {
                    ImageIO.write(image, format, out);
                }
                throw new AssertionError("missing partial write failure");
            } catch (IOException e) {
                // The OpenJDK RGB TIFF writer seeks to BitsPerSample after
                // byte 46. javawc transfers its encoded TIFF in one pass.
                long position = !bulkTiff && format.equals("tiff") && limit >= 46 ? 160 : limit;
                if (out.getStreamPosition() != position)
                    throw new AssertionError("unexpected position " + out.getStreamPosition());
                if (format.equals("tiff")) {
                    int expected = bulkTiff ? limit : Math.min(limit, 46);
                    if (out.writtenEnd != expected)
                        throw new AssertionError("written end " + out.writtenEnd + ", expected " + expected);
                    if (bulkTiff && out.transfers != 1)
                        throw new AssertionError("TIFF transfers " + out.transfers);
                }
                System.out.println(e.getClass().getSimpleName() + " " + e.getMessage() + " "
                        + (e == out.failure || e.getCause() == out.failure) + " "
                        + out.flushed);
            }
            out.close();
        }
    }

    public static void main(String[] args) throws IOException {
        for (boolean direct : new boolean[]{false, true}) {
            check("gif", BufferedImage.TYPE_BYTE_BINARY, direct, false);
            check("GIF", BufferedImage.TYPE_INT_ARGB, direct, false);
            for (String format : new String[]{"png", "bmp", "jpeg", "tiff", "wbmp"}) {
                if (ImageIO.getImageWritersByFormatName(format).hasNext())
                    check(format, format.equals("wbmp") ? BufferedImage.TYPE_BYTE_BINARY :
                            BufferedImage.TYPE_INT_RGB, direct, args.length > 0);
            }
        }
    }
}
