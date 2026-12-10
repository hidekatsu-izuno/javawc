import java.awt.image.BufferedImage;
import java.awt.image.Raster;
import java.awt.image.WritableRaster;

public final class HeadlessRasterProbe {
    private static void failure(String name, Runnable operation) {
        try {
            operation.run();
            System.out.println(name + ":ok");
        } catch (RuntimeException e) {
            System.out.println(name + ":" + e.getClass().getName() + ":" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(3, 2, kind);
            WritableRaster raster = image.getRaster();
            Raster tile = image.getTile(0, 0);
            System.out.println(kind + ":" + raster.getClass().getName()
                    + ":" + (raster == image.getRaster()) + ":" + (raster == tile)
                    + ":" + raster.getWidth() + ":" + raster.getHeight()
                    + ":" + raster.getMinX() + ":" + raster.getMinY()
                    + ":" + raster.getSampleModelTranslateX() + ":" + raster.getSampleModelTranslateY()
                    + ":" + raster.getNumBands() + ":" + raster.getNumDataElements()
                    + ":" + raster.getTransferType() + ":" + (raster.getParent() == null)
                    + ":" + (raster.getWritableParent() == null));
            image.setRGB(1, 1, 0x809751ab);
            for (int band = 0; band < raster.getNumBands(); band++) {
                int original = raster.getSample(1, 1, band);
                int floating = (int) raster.getSampleFloat(1, 1, band);
                int precise = (int) raster.getSampleDouble(1, 1, band);
                if (original != floating || original != precise) {
                    throw new AssertionError("sample representations");
                }
                raster.setSample(1, 1, band, original / 2);
                raster.setSample(2, 0, band, band + 1.75f);
                raster.setSample(0, 0, band, band + 2.875d);
                System.out.println(band + ":" + original + ":" + raster.getSample(1, 1, band)
                        + ":" + raster.getSample(2, 0, band) + ":" + raster.getSample(0, 0, band)
                        + ":" + Integer.toHexString(image.getRGB(1, 1)));
            }
            failure("coordinate", () -> raster.getSample(3, 0, 0));
            failure("write-coordinate", () -> raster.setSample(0, -1, 0, 4));
            failure("band", () -> raster.getSample(0, 0, raster.getNumBands()));
            failure("write-band", () -> raster.setSample(0, 0, -1, 4));
            failure("tile", () -> image.getTile(0, -1));
        }
    }
}
