import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.util.Arrays;
import javax.imageio.ImageIO;

public class ImageIoGifProbe {
    static void read(File path) throws Exception {
        BufferedImage image = ImageIO.read(path);
        int w = image.getWidth(), h = image.getHeight();
        int[] pixels = image.getRGB(0, 0, w, h, null, 0, w);
        System.out.println(w + "x" + h + " " + Arrays.hashCode(pixels));
        if (pixels.length < 20) System.out.println(Arrays.toString(pixels));
    }

    static void save(BufferedImage image, String name) throws Exception {
        File file = new File(name + ".gif");
        System.out.println(ImageIO.write(image, "gif", file));
        read(file);
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            for (String arg : args) read(new File(arg));
            return;
        }
        System.out.println(Arrays.asList(ImageIO.getWriterFormatNames()).contains("GIF"));
        System.out.println(Arrays.asList(ImageIO.getWriterMIMETypes()).contains("image/gif"));
        System.out.println(Arrays.asList(ImageIO.getWriterFileSuffixes()).contains("gif"));
        BufferedImage image = new BufferedImage(5, 7, BufferedImage.TYPE_INT_ARGB);
        save(image, "clear");
        int[] test = {0xff112233, 0x40123456, 0xfeffffff, 0xffabcdef, 0, 0xffff0000};
        image.setRGB(1, 1, 3, 2, test, 0, 3);
        save(image.getSubimage(1, 1, 3, 5), "alpha");
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        System.out.println(ImageIO.write(image, "GIF", out));
        System.out.println(out.toByteArray()[0]);
        BufferedImage rgb = new BufferedImage(53, 39, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < 39; y++)
            for (int x = 0; x < 53; x++)
                rgb.setRGB(x, y, 0xff000000 | (x * 0x12345 + y * 0x789ab));
        save(rgb, "colors");
        save(rgb.getSubimage(1, 2, 16, 16), "full");
        save(new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB), "black");
    }
}
