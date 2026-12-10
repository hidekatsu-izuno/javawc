import java.awt.image.BufferedImage;
import java.awt.image.ColorModel;
import java.util.Arrays;

public final class HeadlessColorTransferProbe {
    static String text(Object value) {
        if (value instanceof int[]) return Arrays.toString((int[]) value);
        if (value instanceof short[]) return Arrays.toString((short[]) value);
        return Arrays.toString((byte[]) value);
    }

    static void failure(ColorModel model, Object pixel, boolean message) {
        try {
            model.getDataElements(0x80123456, pixel);
            System.out.println("ok");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + (message ? ":" + e.getMessage() : ""));
        }
    }

    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(3, 2, kind);
            ColorModel model = image.getColorModel();
            Object array = null;
            for (int color : new int[]{0, -1, 0x80804020, 0xa392fe83, 0x019abcde, 0x80ff34cd}) {
                image.setRGB(1, 1, color);
                Object fromModel = model.getDataElements(color, array);
                Object fromRaster = image.getRaster().getDataElements(1, 1, null);
                if (!text(fromModel).equals(text(fromRaster))) throw new AssertionError("format " + kind);
                System.out.println(kind + ":" + fromModel.getClass().getName() + ":" + text(fromModel)
                        + ":" + (fromModel == array) + ":" + Integer.toHexString(model.getRGB(fromModel)));
                array = fromModel;
            }
            Object empty = array instanceof int[] ? new int[0] : array instanceof short[] ? new short[0] : new byte[0];
            failure(model, "wrong", false);
            failure(model, empty, true);
            if (array instanceof byte[] && ((byte[]) array).length > 1) {
                byte[] partial = new byte[1];
                failure(model, partial, true);
                System.out.println(text(partial));
            }
        }
    }
}
