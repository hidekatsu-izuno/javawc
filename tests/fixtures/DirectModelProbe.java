import java.awt.color.ColorSpace;
import java.awt.image.*;
import java.util.Arrays;

public class DirectModelProbe {
    static void check(DirectColorModel m) {
        System.out.println(m + " " + m.getPixelSize() + " " + m.getTransferType() + " "
            + m.getTransparency() + " " + m.isAlphaPremultiplied() + " "
            + m.getNumComponents() + " " + m.getNumColorComponents() + " "
            + Arrays.toString(m.getComponentSize()) + " " + Arrays.toString(m.getMasks()));
        WritableRaster r = m.createCompatibleWritableRaster(3, 2);
        SampleModel s = m.createCompatibleSampleModel(2, 1);
        System.out.println(m.isCompatibleRaster(r) + " " + m.isCompatibleSampleModel(s) + " "
            + Arrays.toString(s.getSampleSize()));
        BufferedImage image = new BufferedImage(m, r, m.isAlphaPremultiplied(), null);
        System.out.println(image.getType() + " " + (image.getRaster() == r));
        Object old = null;
        for (int rgb : new int[]{0, 0xff000000, 0xffabcdef, 0x803377cc, 0x1199ffee, -1}) {
            Object value = m.getDataElements(rgb, old);
            int[] parts = m.getComponents(value, null, 0);
            int raw = m.getDataElement(parts, 0);
            image.setRGB(1, 0, rgb);
            System.out.println((old == value) + " " + raw + " " + Arrays.toString(parts)
                + " " + m.getRGB(value) + " " + m.getRGB(raw) + " " + image.getRGB(1, 0));
            old = value;
        }
        if (m.hasAlpha()) {
            r.setDataElements(1, 0, m.getDataElements(0x884477bb, null));
            DirectColorModel other = (DirectColorModel)m.coerceData(r, !m.isAlphaPremultiplied());
            System.out.println(other.isAlphaPremultiplied() + " " + Arrays.toString(other.getMasks())
                + " " + other.getRGB(r.getDataElements(1, 0, null)));
        }
    }

    public static void main(String[] args) {
        check(new DirectColorModel(24, 0xff0000, 0xff00, 255));
        check(new DirectColorModel(32, 0xff0000, 0xff00, 255, 0xff000000));
        check(new DirectColorModel(16, 0xf800, 0x7e0, 31));
        check(new DirectColorModel(8, 0xe0, 0x1c, 3));
        check(new DirectColorModel(16, 0xf00, 0xf0, 15, 0xf000));
        check(new DirectColorModel(32, 0xff, 0xff00, 0xff0000, 0xff000000));
        check(new DirectColorModel(32, 0x3ff00000, 0xffc00, 0x3ff, 0xc0000000));
        check(new DirectColorModel(ColorSpace.getInstance(ColorSpace.CS_sRGB),
            16, 0xf00, 0xf0, 15, 0xf000, true, DataBuffer.TYPE_USHORT));
        check(new DirectColorModel(ColorSpace.getInstance(ColorSpace.CS_LINEAR_RGB),
            32, 0xff0000, 0xff00, 255, 0xff000000, false, DataBuffer.TYPE_INT));
        for (int mask : new int[]{0x50, 0x100, -1}) {
            try { new DirectColorModel(8, mask, 0x1c, 3); }
            catch (IllegalArgumentException e) { System.out.println("invalid " + mask); }
        }
    }
}
