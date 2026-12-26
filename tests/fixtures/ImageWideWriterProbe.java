import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.Arrays;
import java.util.Base64;
import javax.imageio.ImageIO;
import javax.imageio.ImageTypeSpecifier;

// Compare writer discovery, ImageIO.write, and explicit writer validation.
public class ImageWideWriterProbe {
    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        for (int i : new int[]{0, 2}) {
            byte[] data = Base64.getDecoder().decode(ImagePngWideProbe.DATA[i]);
            BufferedImage image = ImageIO.read(new ByteArrayInputStream(data));
            ImageTypeSpecifier type = ImageTypeSpecifier.createFromRenderedImage(image);
            for (String format : new String[]{"bmp", "jpeg", "gif", "wbmp"}) {
                System.out.print(i + " " + format + " " + ImageIO.getImageWriters(type, format).hasNext());
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                boolean written = ImageIO.write(image, format, out);
                System.out.println(" " + written + " " + (out.size() > 0));
                for (int[] bands : new int[][]{null, {2,1,0}, {0}, {0,1}, {9}, {}, {3}, {0,1,2,3}}) {
                    System.out.print(Arrays.toString(bands) + " ");
                    try {
                        byte[] encoded = ImageCodecBandsProbe.encode(format, image, bands);
                        ImageCodecBandsProbe.show(ImageIO.read(new ByteArrayInputStream(encoded)));
                    } catch (Exception e) {
                        System.out.println(e.getClass().getName());
                    }
                }
            }
        }
    }
}
