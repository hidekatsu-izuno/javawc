import java.awt.image.BufferedImage;
import java.awt.image.ColorModel;
import java.awt.image.WritableRaster;

public final class HeadlessColorPixelProbe {
    static int integral(Object pixel) {
        if (pixel instanceof int[]) return ((int[]) pixel)[0];
        if (pixel instanceof short[]) return ((short[]) pixel)[0] & 0xffff;
        return ((byte[]) pixel)[0] & 255;
    }

    static String lookup(ColorModel model, int pixel) {
        try {
            return Integer.toHexString(model.getRGB(pixel));
        } catch (RuntimeException e) {
            return e.getClass().getName() + ":" + e.getMessage();
        }
    }

    public static void main(String[] args) {
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            BufferedImage image = new BufferedImage(1, 1, kind);
            WritableRaster raster = image.getRaster();
            ColorModel model = image.getColorModel();
            int hash = 1;
            for (int color : new int[]{0, -1, 0x80804020, 0xa392fe83, 0x019abcde, 0x80ff34cd}) {
                image.setRGB(0, 0, color);
                Object pixel = raster.getDataElements(0, 0, null);
                int rendered = model.getRGB(pixel);
                if (rendered != image.getRGB(0, 0)) throw new AssertionError("format " + kind);
                hash = 31 * hash + rendered;
                System.out.println(kind + ":" + Integer.toHexString(rendered) + ":" + lookup(model, integral(pixel)));
            }
            System.out.println("raw:" + lookup(model, -1) + ":" + lookup(model, 0x12345678) + ":" + hash);
        }
    }
}
