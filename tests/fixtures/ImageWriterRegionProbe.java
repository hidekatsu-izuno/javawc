import java.awt.Rectangle;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.Arrays;
import javax.imageio.*;
import javax.imageio.stream.ImageOutputStream;

public class ImageWriterRegionProbe {
    static byte[] write(BufferedImage src, String format, float quality, boolean region) throws Exception {
        ImageWriter writer = ImageIO.getImageWritersByFormatName(format).next();
        ImageWriteParam param = writer.getDefaultWriteParam();
        if ("BMP".equals(format)) {
            ((javax.imageio.plugins.bmp.BMPImageWriteParam)param).setTopDown(region);
        }
        if (quality >= 0) {
            param.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
            param.setCompressionQuality(quality);
        }
        if (region) {
            param.setSourceRegion(new Rectangle(3, 4, 200, 41));
            param.setSourceSubsampling(3, 4, 1, 2);
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ImageOutputStream out = ImageIO.createImageOutputStream(bytes)) {
            writer.setOutput(out);
            writer.write(null, new IIOImage(src, null, null), param);
        } finally {
            writer.dispose();
        }
        return bytes.toByteArray();
    }
    public static void main(String[] args) throws Exception {
        ImageIO.setUseCache(false);
        BufferedImage image = new BufferedImage(131, 111, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < image.getHeight(); y++)
            for (int x = 0; x < image.getWidth(); x++)
                image.setRGB(x, y, x * 0x1234567 ^ y * 0x456789a);
        for (String format : args) {
            byte[] bytes = write(image, format, -1, true);
            if (format.equals("BMP")) {
                byte[] bottom = write(image, format, -1, false);
                System.out.println("top-down " + (bytes[25] < 0) + "/" + (bottom[25] < 0));
            }
            BufferedImage dst = ImageIO.read(new ByteArrayInputStream(bytes));
            int w = dst.getWidth(), h = dst.getHeight();
            int[] pixels = dst.getRGB(0, 0, w, h, null, 0, w);
            for (int y = 0; y < h; y++)
                for (int x = 0; x < w; x++)
                    if (pixels[y*w+x] != image.getRGB(4+x*3, 6+y*4)) throw new AssertionError(format);
            System.out.println(format + " " + w + "x" + h + " " + Arrays.hashCode(pixels));
        }
        byte[] low = write(image, "JPEG", 0.1f, false);
        byte[] high = write(image, "JPEG", 0.95f, false);
        System.out.println(low.length < high.length);
    }
}
