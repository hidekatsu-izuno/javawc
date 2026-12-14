import java.awt.image.BufferedImage;
import java.io.*;
import java.util.Base64;
import javax.imageio.*;

public final class ImageIoProbe {
    static class Input extends ByteArrayInputStream {
        boolean closed;
        Input(byte[] encoded) { super(encoded); }
        public void close() { closed = true; }
    }
    static class Output extends ByteArrayOutputStream {
        boolean closed;
        public void close() { closed = true; }
    }
    static void describe(BufferedImage im) {
        System.out.println(im.getWidth() + "x" + im.getHeight() + ":" + im.getType());
        for (int y = 0; y < im.getHeight(); ++y) {
            for (int x = 0; x < im.getWidth(); ++x) {
                System.out.println(Integer.toHexString(im.getRGB(x, y)));
            }
        }
    }
    static void png(BufferedImage im) throws Exception {
        Output out = new Output();
        System.out.println(ImageIO.write(im, "PNG", out));
        System.out.println(out.closed);
        Input in = new Input(out.toByteArray());
        describe(ImageIO.read(in));
        System.out.println(in.closed);
    }
    // Cross both the codec's packed-pixel chunk and the stream's byte buffer.
    static void largePng() throws Exception {
        BufferedImage image = new BufferedImage(131, 71, BufferedImage.TYPE_INT_ARGB);
        int[] pixels = new int[131 * 71];
        int seed = 15;
        for (int i = 0; i < pixels.length; i++) {
            seed = 1664525 * seed + 1013904223;
            pixels[i] = seed;
        }
        image.setRGB(0, 0, 131, 71, pixels, 0, 131);
        Output encoded = new Output();
        System.out.println(ImageIO.write(image, "png", encoded));
        System.out.println(encoded.size() > 16384);
        BufferedImage copy = ImageIO.read(new Input(encoded.toByteArray()));
        int[] actual = copy.getRGB(0, 0, 131, 71, null, 0, 131);
        System.out.println(java.util.Arrays.equals(pixels, actual));
    }
    static void jpeg() throws Exception {
        BufferedImage im = new BufferedImage(19, 17, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < im.getHeight(); ++y) {
            for (int x = 0; x < im.getWidth(); ++x) {
                im.setRGB(x, y, 0xff24804c);
            }
        }
        Output out = new Output();
        System.out.println(ImageIO.write(im, "jpg", out));
        byte[] bytes = out.toByteArray();
        System.out.println((bytes[0] & 255) + ":" + (bytes[1] & 255));
        BufferedImage read = ImageIO.read(new Input(bytes));
        System.out.println(read.getWidth() + "x" + read.getHeight() + ":" + read.getType());
        int rgb = read.getRGB(18, 16);
        for (int shift = 0; shift <= 16; shift += 8) {
            int diff = ((rgb >>> shift) & 255) - ((0xff24804c >>> shift) & 255);
            System.out.println(Math.abs(diff) <= 3);
        }
    }
    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            describe(ImageIO.read(new File(args[0])));
            return;
        }
        BufferedImage image = new BufferedImage(5, 4, BufferedImage.TYPE_INT_ARGB);
        image.setRGB(1, 1, 0x80123456);
        image.setRGB(2, 1, 0x00ccee11);
        image.setRGB(1, 2, 0xff9822ab);
        image.setRGB(2, 2, 0x3f784412);
        BufferedImage sub = image.getSubimage(1, 1, 2, 2);
        png(sub);
        BufferedImage rgb = new BufferedImage(1, 1, BufferedImage.TYPE_3BYTE_BGR);
        rgb.setRGB(0, 0, 0xffabcdef);
        png(rgb);
        largePng();
        jpeg();
        Input gif = new Input(Base64.getDecoder().decode("R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAkwBADs="));
        BufferedImage frame = ImageIO.read(gif);
        System.out.println(frame.getWidth() + "x" + frame.getHeight());
        System.out.println(Integer.toHexString(frame.getRGB(0, 0)));
        try {
            System.out.println(ImageIO.write(image, "jpeg", new Output()));
        } catch (IIOException expected) {
            System.out.println("alpha rejected by writer");
        }
        System.out.println(ImageIO.write(image, "missing", new Output()));
        System.out.println(ImageIO.write(image, "PnG", new Output()));
        System.out.println(ImageIO.read(new Input(new byte[] { 1, 2, 3 })) == null);
        try {
            ImageIO.read((InputStream) null);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageIO.read(new Input(new byte[] {-119,80,78,71,13,10,26,10}));
        } catch (IIOException expected) {
            System.out.println("truncated");
        }
        File path = new File("encoded.png");
        System.out.println(ImageIO.write(sub, "png", path));
        describe(ImageIO.read(path));
    }
}
