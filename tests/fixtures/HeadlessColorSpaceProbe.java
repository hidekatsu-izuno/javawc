import java.awt.color.ColorSpace;
import java.awt.image.BufferedImage;

public final class HeadlessColorSpaceProbe {
    private static void failure(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + ":ok");
        } catch (RuntimeException e) {
            System.out.println(label + ":" + e.getClass().getName() + ":" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        for (int id : new int[] {ColorSpace.CS_sRGB, ColorSpace.CS_CIEXYZ, ColorSpace.CS_PYCC,
                ColorSpace.CS_GRAY, ColorSpace.CS_LINEAR_RGB}) {
            ColorSpace space = ColorSpace.getInstance(id);
            System.out.println(id + ":" + space.getClass().getName() + ":" + space.getType()
                    + ":" + space.getNumComponents() + ":" + space.isCS_sRGB() + ":" + (space == ColorSpace.getInstance(id)));
            for (int band = 0; band < space.getNumComponents(); band++) {
                System.out.println(space.getName(band) + ":" + space.getMinValue(band) + ":" + space.getMaxValue(band));
            }
            failure("name", () -> space.getName(-1));
            failure("min", () -> space.getMinValue(space.getNumComponents()));
            failure("max", () -> space.getMaxValue(-1));
        }
        for (int kind = BufferedImage.TYPE_INT_RGB; kind <= BufferedImage.TYPE_BYTE_INDEXED; kind++) {
            ColorSpace actual = new BufferedImage(1, 1, kind).getColorModel().getColorSpace();
            System.out.println(kind + ":" + (ColorSpace.getInstance(ColorSpace.CS_sRGB) == actual)
                    + ":" + (ColorSpace.getInstance(ColorSpace.CS_GRAY) == actual));
        }
        failure("factory", () -> ColorSpace.getInstance(17));
    }
}
