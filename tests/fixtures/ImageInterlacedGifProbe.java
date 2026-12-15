import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.ImageIO;

// Generate reference files on OpenJDK, then pass their directory to the
// guest. Row colors identify missing and misplaced scan lines independently.
public class ImageInterlacedGifProbe {
    public static void main(String[] args) throws Exception {
        for (int h = 1; h <= 6; h++) {
            File file = new File("rows-" + h + ".gif");
            if (args.length > 0) {
                BufferedImage image = new BufferedImage(1, h, BufferedImage.TYPE_INT_RGB);
                for (int y = 0; y < h; y++) image.setRGB(0, y, y + 1);
                ImageIO.write(image, "gif", file);
            }
            BufferedImage decoded = ImageIO.read(file);
            for (int y = 0; y < h; y++) System.out.print(decoded.getRGB(0, y) & 255);
            System.out.println();
        }
    }
}
