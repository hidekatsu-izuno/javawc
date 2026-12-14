import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.net.URL;
import javax.imageio.IIOException;
import javax.imageio.ImageIO;

public class ImageIoResourceProbe {
    public static void main(String[] args) throws Exception {
        URL url = ImageIoResourceProbe.class.getResource("/pixel.gif");
        BufferedImage img = ImageIO.read(url);
        System.out.println(img.getWidth() + "x" + img.getHeight());
        System.out.println(Integer.toHexString(img.getRGB(0, 0)));
        try {
            ImageIO.read(new File("missing.png"));
        } catch (IIOException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageIO.read((URL) null);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageIO.write(null, "png", new ByteArrayOutputStream());
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageIO.write(img, null, new ByteArrayOutputStream());
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
