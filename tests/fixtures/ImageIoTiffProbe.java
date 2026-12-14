import java.awt.image.BufferedImage;
import java.io.File;
import java.util.Arrays;
import javax.imageio.ImageIO;

public class ImageIoTiffProbe {
    static void read(File f) throws Exception {
        BufferedImage image = ImageIO.read(f);
        System.out.println(image.getWidth() + "x" + image.getHeight());
        for (int y = 0; y < image.getHeight(); y++) {
            for (int x = 0; x < image.getWidth(); x++)
                System.out.println(image.getRGB(x, y));
        }
    }
    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            for (String name : args) read(new File(name));
            return;
        }
        System.out.println(Arrays.asList(ImageIO.getReaderMIMETypes()).contains("image/tiff"));
        System.out.println(Arrays.asList(ImageIO.getWriterFileSuffixes()).contains("tif"));
        for (int type : new int[]{BufferedImage.TYPE_INT_RGB, BufferedImage.TYPE_INT_ARGB}) {
            BufferedImage image = new BufferedImage(3, 2, type);
            for (int i = 0; i < 6; ++i)
                image.setRGB(i % 3, i / 3, (i * 51 << 24) | 0x134578 + i);
            File file = new File("image" + type + ".tif");
            System.out.println(ImageIO.write(image, type == 1 ? "tif" : "TIFF", file));
            read(file);
        }
    }
}
