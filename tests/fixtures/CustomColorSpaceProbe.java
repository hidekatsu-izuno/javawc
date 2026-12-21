import java.awt.Transparency;
import java.awt.color.ColorSpace;
import java.awt.image.BufferedImage;
import java.awt.image.ComponentColorModel;
import java.awt.image.DataBuffer;
import java.awt.image.DirectColorModel;
import java.awt.image.WritableRaster;
import java.util.Arrays;

public class CustomColorSpaceProbe {
    static class Pair extends ColorSpace {
        final float[] result = {0, 0, 42};

        Pair() { super(TYPE_2CLR, 2); }

        public float[] toRGB(float[] v) {
            return new float[]{v[1], 0, v[0]};
        }

        public float[] fromRGB(float[] rgb) {
            result[0] = rgb[2];
            result[1] = rgb[0];
            return result;
        }

        public float[] toCIEXYZ(float[] v) { return new float[]{0, v[0], v[1]}; }
        public float[] fromCIEXYZ(float[] v) { return new float[]{v[1], v[2]}; }
    }

    static class Range extends Pair {
        public float getMinValue(int index) { return index == 0 ? -1 : 0; }
        public float getMaxValue(int index) { return index == 0 ? 1 : 4; }
    }

    static void checkRanges() {
        ComponentColorModel m = new ComponentColorModel(new Range(), true, true,
                Transparency.TRANSLUCENT, DataBuffer.TYPE_BYTE);
        float[] values = {-0.5f, 3f, 0.5f};
        byte[] data = (byte[]) m.getDataElements(values, 0, null);
        System.out.println(Arrays.toString(data));
        float[] decoded = m.getNormalizedComponents(data, null, 0);
        for (float v : decoded) System.out.println(Math.round(v * 1000));
    }

    static void check(Pair space, boolean alpha, boolean pre) {
        ComponentColorModel model = new ComponentColorModel(space, alpha, pre,
                alpha ? Transparency.TRANSLUCENT : Transparency.OPAQUE, DataBuffer.TYPE_BYTE);
        System.out.println(model.getColorSpace() == space);
        byte[] data = new byte[model.getNumComponents()];
        System.out.println(model.getDataElements(0x804022c0, data) == data);
        System.out.println(Arrays.toString(data));
        System.out.println(Integer.toHexString(model.getRGB(data)));
        System.out.println(model.getRed(data));
        System.out.println(model.getBlue(data));
        System.out.println((int) space.result[2]);
        BufferedImage image = new BufferedImage(model,
                model.createCompatibleWritableRaster(2, 1), pre, null);
        image.setRGB(1, 0, 0x80706050);
        System.out.println(Integer.toHexString(image.getRGB(1, 0)));
    }

    static class Reversed extends ColorSpace {
        int calls;
        Reversed() { super(TYPE_RGB, 3); }
        public float[] toRGB(float[] v) {
            calls++;
            return new float[]{v[2], v[1], v[0]};
        }
        public float[] fromRGB(float[] rgb) {
            return new float[]{rgb[2], rgb[1], rgb[0]};
        }
        public float[] toCIEXYZ(float[] v) { throw new AssertionError(); }
        public float[] fromCIEXYZ(float[] v) { throw new AssertionError(); }
    }

    static void packed(Reversed space, DirectColorModel model) {
        System.out.println(model.getColorSpace() == space);
        boolean pre = model.isAlphaPremultiplied();
        WritableRaster raster = model.createCompatibleWritableRaster(2, 1);
        BufferedImage image = new BufferedImage(model, raster, pre, null);
        Object data = null;
        for (int argb : new int[]{0x804022c0, 0xff13a7ff, 0, 0x00112233}) {
            data = model.getDataElements(argb, data);
            int[] components = model.getComponents(data, null, 0);
            System.out.println(Arrays.toString(components));
            int pixel = model.getDataElement(components, 0);
            space.calls = 0;
            System.out.println(model.getAlpha(pixel));
            System.out.println(model.getAlpha(data));
            System.out.println(space.calls);
            System.out.println(Integer.toHexString(model.getRGB(pixel)));
            System.out.println(Integer.toHexString(model.getRGB(data)));
            image.setRGB(1, 0, argb);
            System.out.println(Integer.toHexString(image.getRGB(1, 0)));
        }
        if (model.hasAlpha()) {
            image.setRGB(1, 0, 0x804422cc);
            DirectColorModel other = (DirectColorModel) model.coerceData(raster, !pre);
            System.out.println(other.getColorSpace() == space);
            System.out.println(Integer.toHexString(other.getRGB(raster.getDataElements(1, 0, null))));
        }
    }

    static void checkPacked() {
        Reversed space = new Reversed();
        packed(space, new DirectColorModel(space, 16, 0xf800, 0x7e0, 31, 0,
                false, DataBuffer.TYPE_USHORT));
        packed(space, new DirectColorModel(space, 32, 0xff0000, 0xff00, 255, 0xff000000,
                true, DataBuffer.TYPE_INT));
        packed(space, new DirectColorModel(space, 32, 0x3ff00000, 0xffc00, 0x3ff, 0xc0000000,
                false, DataBuffer.TYPE_INT));
        try {
            Reversed bad = new Reversed() {
                public float getMinValue(int i) { return i == 2 ? -1 : 0; }
            };
            new DirectColorModel(bad, 16, 0xf800, 0x7e0, 31, 0, false, DataBuffer.TYPE_USHORT);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        Pair pair = new Pair();
        ColorSpace space = pair;
        System.out.println(space.getType());
        System.out.println(space.getNumComponents());
        System.out.println(space.isCS_sRGB());
        System.out.println(space.getName(1));
        System.out.println((int) space.getMinValue(0));
        System.out.println((int) space.getMaxValue(1));
        try {
            System.out.println(space.getName(2));
        } catch (IllegalArgumentException expected) {
            System.out.println("range");
        }
        float[] values = space.fromCIEXYZ(space.toCIEXYZ(new float[]{3, 5}));
        System.out.println((int) values[0] + (int) values[1]);
        check(pair, false, false);
        check(pair, true, false);
        check(pair, true, true);
        checkRanges();
        checkPacked();
    }
}
