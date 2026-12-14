// Reference fixture generator, run only on OpenJDK.
import java.awt.image.BufferedImage;
import java.io.File;
import javax.imageio.IIOImage;
import javax.imageio.ImageIO;
import javax.imageio.ImageWriteParam;
import javax.imageio.ImageWriter;
import javax.imageio.stream.ImageOutputStream;

public class TiffStripWriter {
    public static void main(String[] args) throws Exception {
        BufferedImage raster = new BufferedImage(151, 41, BufferedImage.TYPE_INT_RGB);
        for (int y = 0; y < raster.getHeight(); y++)
            for (int x = 0; x < raster.getWidth(); x++)
                raster.setRGB(x, y, x < 80 ? 0x333333 : (x * 0x123456 + y));
        for (String compression : args) {
            ImageWriter writer = ImageIO.getImageWritersByFormatName("TIFF").next();
            try (ImageOutputStream out = ImageIO.createImageOutputStream(new File(compression + ".tif"))) {
                writer.setOutput(out);
                ImageWriteParam params = writer.getDefaultWriteParam();
                params.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
                params.setCompressionType(compression);
                writer.write(null, new IIOImage(raster, null, null), params);
            } finally {
                writer.dispose();
            }
        }
    }
}
