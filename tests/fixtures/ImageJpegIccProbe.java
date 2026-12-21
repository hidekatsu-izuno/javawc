import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.ImageIO;
import javax.imageio.ImageReader;
import javax.imageio.ImageReadParam;
import javax.imageio.stream.ImageInputStream;

public class ImageJpegIccProbe {
    static void reader(String file, int mode) {
        ImageReader reader = ImageIO.getImageReadersByFormatName("jpeg").next();
        System.out.print(file + " reader " + mode + " ");
        try (ImageInputStream input = ImageIO.createImageInputStream(new File(file))) {
            reader.setInput(input);
            ImageReadParam p = reader.getDefaultReadParam();
            p.setSourceSubsampling(2, 2, 0, 0);
            if (mode == 1) p.setDestination(new BufferedImage(16, 4, BufferedImage.TYPE_INT_RGB));
            if (mode == 2) p.setSourceBands(new int[]{2, 1, 0});
            if (mode == 3) p.setDestinationBands(new int[]{2, 1, 0});
            BufferedImage image = reader.read(0, p);
            System.out.println(image.getType() + " " + Integer.toHexString(image.getRGB(4, 0))
                    + "/" + image.getRaster().getSample(4, 0, 0));
        } catch (Exception e) {
            System.out.println(e.getClass().getName());
        } finally {
            reader.dispose();
        }
    }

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
            for (int mode = 0; mode < 4; ++mode) reader(file, mode);
        }
    }
}
