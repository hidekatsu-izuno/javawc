import java.awt.image.BufferedImage;
import java.io.*;
import java.nio.file.Files;
import java.util.Arrays;
import javax.imageio.ImageIO;

public final class ImageIoBitmapProbe {
    // JDKs may install other codecs. Check the names of the codecs provided
    // by both engines, without relying on provider registration order.
    static void verify(String[] actual, String... expected) {
        for (String name : expected) {
            boolean found = false;
            for (String candidate : actual) {
                if (name.equals(candidate)) found = true;
            }
            if (!found) throw new AssertionError(name);
        }
        Arrays.fill(actual, "changed");
    }

    static void formats() {
        for (int i = 0; i < 2; i++) {
            String[] readers = ImageIO.getReaderFormatNames();
            String[] writers = ImageIO.getWriterFormatNames();
            String[] mimes = ImageIO.getReaderMIMETypes();
            String[] types = ImageIO.getWriterMIMETypes();
            String[] read = ImageIO.getReaderFileSuffixes();
            String[] write = ImageIO.getWriterFileSuffixes();
            verify(readers, "gif", "GIF", "png", "PNG", "JPEG", "jpeg", "jpg", "JPG", "bmp", "BMP", "wbmp", "WBMP");
            verify(writers, "png", "PNG", "JPEG", "jpeg", "jpg", "JPG", "bmp", "BMP", "wbmp", "WBMP");
            verify(mimes, "image/gif", "image/png", "image/x-png", "image/jpeg", "image/bmp", "image/vnd.wap.wbmp");
            verify(types, "image/png", "image/x-png", "image/jpeg", "image/bmp", "image/vnd.wap.wbmp");
            verify(read, "gif", "png", "jpg", "jpeg", "bmp", "wbmp");
            verify(write, "png", "jpg", "jpeg", "bmp", "wbmp");
        }
        System.out.println("formats OK");
    }

    static BufferedImage create(boolean binary) {
        int width = binary ? 131 : 7;
        BufferedImage im = new BufferedImage(width, 5, binary ? BufferedImage.TYPE_BYTE_BINARY
                                                              : BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < im.getHeight(); y++) {
            for (int x = 0; x < width; x++) {
                int rgb = binary ? ((x + y * 3) % 7 == 2 ? 0xffffffff : 0xff000000)
                        : (0xff000000 | x * 0x200003 | y * 0x002010);
                im.setRGB(x, y, rgb);
            }
        }
        return im;
    }

    static void compare(BufferedImage image, BufferedImage read) {
        int w = image.getWidth(), h = image.getHeight();
        System.out.println(read.getWidth() + "x" + read.getHeight() + ":" + read.getType());
        int[] a = image.getRGB(0, 0, w, h, null, 0, w);
        int[] b = read.getRGB(0, 0, w, h, null, 0, w);
        if (!Arrays.equals(a, b)) throw new AssertionError("pixel mismatch");
    }

    static void test(boolean binary) throws Exception {
        BufferedImage image = create(binary);
        String name = binary ? "WBMP" : "BMP";
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        System.out.println(ImageIO.write(image, name, out));
        byte[] bytes = out.toByteArray();
        compare(image, ImageIO.read(new ByteArrayInputStream(bytes)));
        File file = new File(binary ? "sample.wbmp" : "sample.bmp");
        byte[] prior = new byte[4096];
        Arrays.fill(prior, (byte) 37);
        Files.write(file.toPath(), prior);
        System.out.println(ImageIO.write(image, "missing", file));
        System.out.println(Arrays.equals(prior, Files.readAllBytes(file.toPath())));
        System.out.println(ImageIO.write(image, binary ? "wbmp" : "bmp", file));
        System.out.println(Arrays.equals(bytes, Files.readAllBytes(file.toPath())));
        compare(image, ImageIO.read(file));
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 2) {
            compare(create(false), ImageIO.read(new File(args[0])));
            compare(create(true), ImageIO.read(new File(args[1])));
            return;
        }
        formats();
        test(false);
        test(true);
        System.out.println(ImageIO.write(create(false), "WBMP", new ByteArrayOutputStream()));
        BufferedImage alpha = new BufferedImage(2, 1, BufferedImage.TYPE_INT_ARGB);
        System.out.println(ImageIO.write(alpha, "bmp", new ByteArrayOutputStream()));
    }
}
