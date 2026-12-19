import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.ImageIO;

public class ImageJpegIccProbe {
    public static void main(String[] args) throws Exception {
        for (String file : args) {
            System.out.print(file + " ");
            try {
                BufferedImage image = ImageIO.read(new File(file));
                System.out.print(image.getType() + " " + image.getColorModel().getColorSpace().isCS_sRGB());
                for (int x = 0; x < 32; x += 8)
                    System.out.print(" " + Integer.toHexString(image.getRGB(x, 0))
                            + "/" + image.getRaster().getSample(x, 0, 0));
                System.out.println();
            } catch (Exception e) {
                System.out.println(e.getClass().getName());
            }
        }
    }
}
