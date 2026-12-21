import java.awt.color.ColorSpace;
import java.awt.image.*;
import java.util.Arrays;

public class ComponentModelProbe {
    static ColorSpace rgb = ColorSpace.getInstance(ColorSpace.CS_sRGB);
    static ColorSpace gray = ColorSpace.getInstance(ColorSpace.CS_GRAY);

    static void info(ComponentColorModel m) {
        System.out.println(m.getPixelSize() + " " + m.getTransferType() + " "
            + m.getNumComponents() + " " + m.getNumColorComponents() + " " + m.hasAlpha()
            + " " + m.isAlphaPremultiplied() + " " + m.getTransparency() + " "
            + (m.getColorSpace() == rgb) + " " + Arrays.toString(m.getComponentSize()));
    }

    static void check(ComponentColorModel m) {
        info(m);
        ComponentSampleModel sm = (ComponentSampleModel)m.createCompatibleSampleModel(3, 2);
        WritableRaster r = m.createCompatibleWritableRaster(3, 2);
        System.out.println((sm instanceof PixelInterleavedSampleModel) + " "
            + Arrays.toString(sm.getBandOffsets()) + " " + sm.getPixelStride() + " "
            + sm.getScanlineStride() + " " + m.isCompatibleSampleModel(sm) + " "
            + m.isCompatibleRaster(r) + " " + r.getTransferType());
        BufferedImage image = new BufferedImage(m, r, m.isAlphaPremultiplied(), null);
        Object old = null;
        for (int argb : new int[]{0xffabcdef, 0x804488cc, 0x00000000, -1}) {
            Object value = m.getDataElements(argb, old);
            image.setRGB(1, 1, argb);
            System.out.println((value == old) + " " + m.getRGB(value) + " " + image.getRGB(1, 1)
                + " " + m.getRed(value) + " " + m.getAlpha(value));
            old = value;
        }
        float[] channels = {0.25f, 0.5f, 0.75f, 0.5f};
        Object raw = m.getDataElements(channels, 0, null);
        r.setDataElements(0, 0, raw);
        float[] normalized = m.getNormalizedComponents(r.getDataElements(0, 0, null), null, 0);
        for (float v : normalized) System.out.println(Math.round(v * 10000));
        if (m.hasAlpha()) {
            ColorModel flipped = m.coerceData(r, !m.isAlphaPremultiplied());
            info((ComponentColorModel)flipped);
            System.out.println(flipped.getRGB(r.getDataElements(0, 0, null)));
        }
    }

    static void doublePrecision() {
        ComponentColorModel m = new ComponentColorModel(rgb, true, false, 3, DataBuffer.TYPE_DOUBLE);
        WritableRaster r = m.createCompatibleWritableRaster(1, 1);
        double[] values = {0.1234567891234, 0.9876543219876, 0.333333333333, 0.50000000001};
        r.setDataElements(0, 0, values);
        ColorModel pre = m.coerceData(r, true);
        double[] result = (double[])r.getDataElements(0, 0, null);
        for (double v : result) System.out.println(Double.doubleToLongBits(v));
        pre.coerceData(r, false);
        result = (double[])r.getDataElements(0, 0, null);
        for (double v : result) System.out.println(Double.doubleToLongBits(v));
    }

    public static void main(String[] args) {
        doublePrecision();
        for (int ty = 0; ty <= 5; ty++) {
            ComponentColorModel implicit = new ComponentColorModel(rgb, true, false, 3, ty);
            info(implicit);
            int[] widths = {10,10,10,10};
            ComponentColorModel m = new ComponentColorModel(rgb, ty == 3 ? widths : null,
                true, true, 3, ty);
            widths[0] = 1;
            check(m);
            if (ty == 2 || ty >= 4) info(new ComponentColorModel(rgb, new int[]{1}, false, true, 2, ty));
        }
        check(new ComponentColorModel(rgb, new int[]{5,6,5}, false, false, 1, 0));
        check(new ComponentColorModel(gray, true, false, 3, 1));
        check(new ComponentColorModel(gray, false, true, 3, 0));
        for (int[] bits : new int[][]{{1}, {0,0,0}, {8,-1,8}}) {
            try { new ComponentColorModel(rgb, bits, false, false, 1, 0); }
            catch (IllegalArgumentException expected) { System.out.println("bad bits"); }
        }
        try { new ComponentColorModel(rgb, true, false, 4, 1); }
        catch (IllegalArgumentException expected) { System.out.println("bad transparency"); }
        try { new ComponentColorModel(rgb, true, false, 3, 32); }
        catch (IllegalArgumentException expected) { System.out.println("bad transfer"); }
    }
}
