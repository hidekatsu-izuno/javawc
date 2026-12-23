import java.awt.color.ColorSpace;
import java.awt.image.*;
import javax.imageio.ImageTypeSpecifier;

public class ImageFactoriesProbe {
    static void describe(ImageTypeSpecifier spec) {
        SampleModel model = spec.getSampleModel();
        System.out.println(spec.getNumComponents() + "/" + spec.getNumBands() + "/"
            + spec.getBitsPerBand(0) + "/" + model.getDataType() + "/"
            + spec.getColorModel().hasAlpha() + "/" + spec.getColorModel().isAlphaPremultiplied());
        if (model instanceof PixelInterleavedSampleModel interleaved) {
            System.out.println("stride=" + interleaved.getPixelStride());
        } else if (model instanceof BandedSampleModel banded) {
            System.out.println("bank=" + banded.getBankIndices()[0]);
        } else if (model instanceof MultiPixelPackedSampleModel packed) {
            System.out.println("depth=" + packed.getPixelBitStride());
        } else if (model instanceof SinglePixelPackedSampleModel packed) {
            System.out.println("mask=" + packed.getBitMasks()[0]);
        }
    }

    public static void main(String[] args) {
        ColorSpace rgb = ColorSpace.getInstance(ColorSpace.CS_sRGB);
        describe(ImageTypeSpecifier.createPacked(rgb, 0xff0000, 0xff00, 0xff, 0xff000000,
            DataBuffer.TYPE_INT, true));
        describe(ImageTypeSpecifier.createInterleaved(rgb, new int[]{4, 2, 0},
            DataBuffer.TYPE_BYTE, false, false));
        describe(ImageTypeSpecifier.createBanded(rgb, new int[]{2, 1, 0}, new int[]{0, 0, 0},
            DataBuffer.TYPE_USHORT, false, false));
        describe(ImageTypeSpecifier.createGrayscale(8, DataBuffer.TYPE_BYTE, false));
        describe(ImageTypeSpecifier.createGrayscale(16, DataBuffer.TYPE_USHORT, false, true));
        ImageTypeSpecifier gray = ImageTypeSpecifier.createGrayscale(4, DataBuffer.TYPE_BYTE, false);
        describe(gray);
        System.out.println(((IndexColorModel) gray.getColorModel()).getRed(7));
        byte[] lut = {0, 64, -128, -1};
        ImageTypeSpecifier indexed = ImageTypeSpecifier.createIndexed(lut, lut, lut, lut, 2, DataBuffer.TYPE_BYTE);
        describe(indexed);
        lut[1] = 0;
        System.out.println(((IndexColorModel) indexed.getColorModel()).getAlpha(1));
        describe(ImageTypeSpecifier.createIndexed(lut, lut, lut, null, 2, DataBuffer.TYPE_BYTE));
        try {
            ImageTypeSpecifier.createGrayscale(3, DataBuffer.TYPE_BYTE, false);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageTypeSpecifier.createIndexed(lut, lut, lut, null, 1, DataBuffer.TYPE_BYTE);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageTypeSpecifier.createInterleaved(rgb, new int[]{0}, DataBuffer.TYPE_BYTE, false, false);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        // Multiple invalid arguments expose the different factory validation orders.
        try {
            ImageTypeSpecifier.createBanded(rgb, new int[]{0}, new int[]{0, 0},
                DataBuffer.TYPE_UNDEFINED, false, false);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageTypeSpecifier.createBanded(rgb, new int[]{0}, new int[]{0},
                DataBuffer.TYPE_UNDEFINED, false, false);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            ImageTypeSpecifier.createInterleaved(rgb, new int[]{0},
                DataBuffer.TYPE_UNDEFINED, false, false);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
