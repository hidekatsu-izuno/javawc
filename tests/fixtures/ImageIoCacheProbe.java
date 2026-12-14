import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import javax.imageio.ImageIO;

public class ImageIoCacheProbe {
    static final File directory = new File("cache");
    static boolean seen;

    static class Empty extends InputStream {
        public int read() {
            seen = directory.list().length != 0;
            return -1;
        }
    }

    static class Sink extends OutputStream {
        public void write(int value) {
            seen = directory.list().length != 0;
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ImageIO.getUseCache());
        System.out.println(ImageIO.getCacheDirectory() == null);
        System.out.println(directory.mkdir());
        ImageIO.setCacheDirectory(directory);
        try {
            ImageIO.setCacheDirectory(new File("absent"));
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        System.out.println(ImageIO.getCacheDirectory() == directory);
        BufferedImage image = new BufferedImage(2, 1, BufferedImage.TYPE_INT_RGB);
        image.setRGB(1, 0, 0xff8899aa);
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        System.out.println(ImageIO.write(image, "png", output));
        byte[] data = output.toByteArray();
        System.out.println(ImageIO.read(new ByteArrayInputStream(data)).getRGB(1, 0));
        // Observe cache files while the stream is live, including the
        // unsupported-input case. They must be gone after each call.
        for (int j = 0; j < 2; ++j) {
            ImageIO.setUseCache(j == 0);
            seen = false;
            ImageIO.write(image, "png", new Sink());
            System.out.println(seen);
            System.out.println(directory.list().length);
            seen = false;
            System.out.println(ImageIO.read(new Empty()) == null);
            System.out.println(seen);
            System.out.println(directory.list().length);
        }
        ImageIO.setUseCache(true);
        System.out.println(directory.delete());
        try {
            ImageIO.read(new ByteArrayInputStream(data));
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        try {
            ImageIO.write(image, "png", output);
            throw new AssertionError();
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        ImageIO.setUseCache(false);
        System.out.println(ImageIO.getUseCache());
        System.out.println(ImageIO.getCacheDirectory() == directory);
        System.out.println(ImageIO.read(new ByteArrayInputStream(data)).getRGB(1, 0));
        System.out.println(ImageIO.write(image, "png", output));
        ImageIO.setCacheDirectory(null);
        ImageIO.setUseCache(true);
        System.out.println(ImageIO.getUseCache());
        System.out.println(ImageIO.getCacheDirectory() == null);
    }
}
