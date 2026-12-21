import java.awt.image.*;
import java.util.Arrays;

public class ColorRasterProbe {
    private static void check(int type) {
        BufferedImage image = new BufferedImage(5, 4, type);
        ColorModel model = image.getColorModel();
        WritableRaster raster = image.getRaster();
        System.out.println("type " + type + " " + (image.getAlphaRaster() != null)
                + " " + model.isCompatibleSampleModel(null));
        for (int other = 1; other <= 13; other++) {
            Raster candidate = new BufferedImage(2, 3, other).getRaster();
            System.out.println(other + " " + model.isCompatibleRaster(candidate)
                    + " " + model.isCompatibleSampleModel(candidate.getSampleModel()));
        }
        int[] order = new int[raster.getNumBands()];
        for (int i = 0; i < order.length; i++) order[i] = order.length - i - 1;
        Raster reverse = raster.createChild(0, 0, 3, 2, -2, 3, order);
        System.out.println(model.isCompatibleRaster(reverse) + " "
                + model.isCompatibleSampleModel(reverse.getSampleModel()));
        WritableRaster moved = raster.createWritableTranslatedChild(-2, 5);
        WritableRaster alpha = model.getAlphaRaster(moved);
        if (alpha == null) {
            if (image.getAlphaRaster() != null) throw new AssertionError();
            return;
        }
        if (alpha.getWritableParent() != moved || alpha.getDataBuffer() != raster.getDataBuffer())
            throw new AssertionError();
        System.out.println(alpha.getBounds() + " " + alpha.getNumBands() + " "
                + model.isCompatibleRaster(alpha) + " "
                + model.isCompatibleSampleModel(alpha.getSampleModel()));
        image.setRGB(1, 1, 0x80402010);
        System.out.println(alpha.getSample(-1, 6, 0));
        alpha.setSample(-1, 6, 0, 192);
        System.out.println(Arrays.toString(raster.getPixel(1, 1, (int[])null)));
        BufferedImage sub = image.getSubimage(1, 1, 2, 2);
        WritableRaster view = sub.getAlphaRaster();
        System.out.println(view.getBounds() + " " + view.getSample(0, 0, 0));
        view.setSamples(0, 0, 2, 2, 0, new int[]{21, 43, 65, 87});
        System.out.println(Arrays.toString(image.getAlphaRaster().getPixels(0, 0, 5, 4, (int[])null)));
    }

    private static void transparentPalette() throws Exception {
        // A one-pixel GIF with palette entry zero marked transparent.
        byte[] gif = {
            'G','I','F','8','9','a', 1,0,1,0, -128,0,0, 0,0,0, -1,-1,-1,
            33,-7,4,1,0,0,0,0, 44,0,0,0,0,1,0,1,0,0, 2,2,68,1,0,59
        };
        BufferedImage image = javax.imageio.ImageIO.read(new java.io.ByteArrayInputStream(gif));
        ColorModel model = image.getColorModel();
        if (!model.hasAlpha() || image.getAlphaRaster() != null ||
                model.getAlphaRaster(image.getRaster()) != null) throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        transparentPalette();
        for (int i = 1; i <= 13; i++) check(i);
        ColorModel model = ColorModel.getRGBdefault();
        WritableRaster raster = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB).getRaster();
        System.out.println(model.isCompatibleRaster(raster) + " " + model.getAlphaRaster(raster).getNumBands());
    }
}
