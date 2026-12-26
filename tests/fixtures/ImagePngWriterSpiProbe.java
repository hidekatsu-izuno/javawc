import java.awt.color.ColorSpace;
import java.awt.image.BufferedImage;
import java.awt.image.DataBuffer;
import javax.imageio.ImageIO;
import javax.imageio.ImageTypeSpecifier;
import javax.imageio.ImageWriter;
import javax.imageio.spi.ImageWriterSpi;

public class ImagePngWriterSpiProbe {
    static void check(ImageWriterSpi spi, ImageTypeSpecifier spec) {
        boolean available = ImageIO.getImageWriters(spec, "png").hasNext();
        System.out.println(spec.getNumBands() + "/" + spec.getBitsPerBand(0) + " "
                + spi.canEncodeImage(spec) + "/" + available);
    }

    public static void main(String[] args) {
        ImageWriter writer = ImageIO.getImageWritersByFormatName("png").next();
        try {
            ImageWriterSpi spi = writer.getOriginatingProvider();
            for (int type = 1; type <= 13; type++)
                check(spi, ImageTypeSpecifier.createFromBufferedImageType(type));
            byte[] palette = {0, 64, -128, -1};
            check(spi, ImageTypeSpecifier.createIndexed(palette, palette, palette, palette,
                    2, DataBuffer.TYPE_BYTE));
            ColorSpace rgb = ColorSpace.getInstance(ColorSpace.CS_sRGB);
            for (int type : new int[]{DataBuffer.TYPE_BYTE, DataBuffer.TYPE_USHORT,
                    DataBuffer.TYPE_INT, DataBuffer.TYPE_FLOAT, DataBuffer.TYPE_DOUBLE}) {
                check(spi, ImageTypeSpecifier.createInterleaved(rgb, new int[]{2, 1, 0},
                        type, false, false));
                check(spi, ImageTypeSpecifier.createInterleaved(rgb, new int[]{3, 2, 1, 0},
                        type, true, false));
            }
        } finally {
            writer.dispose();
        }
    }
}
