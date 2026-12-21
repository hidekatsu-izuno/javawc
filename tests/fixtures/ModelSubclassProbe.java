import java.awt.color.ColorSpace;
import java.awt.image.*;
import java.util.Arrays;

public class ModelSubclassProbe {
    static ColorSpace rgb = ColorSpace.getInstance(ColorSpace.CS_sRGB);
    static ColorSpace gray = ColorSpace.getInstance(ColorSpace.CS_GRAY);

    static class Plain extends ColorModel {
        final int bias;
        Plain(int bits) { super(bits); bias = 7; }
        Plain(int[] sizes, boolean alpha, int transparency) {
            super(16, sizes, gray, alpha, true, transparency, DataBuffer.TYPE_USHORT);
            bias = 3;
        }
        public int getRed(int v) { return (v + bias) & 255; }
        public int getGreen(int v) { return v >>> 8 & 255; }
        public int getBlue(int v) { return v & 255; }
        public int getAlpha(int v) { return hasAlpha() ? 127 : 255; }
        void fields() { System.out.println(pixel_bits + " " + transferType + " " + bias); }
    }

    static class Packed extends PackedColorModel {
        Packed(ColorSpace space, int[] masks, int alpha) {
            super(space, 16, masks, alpha, true, TRANSLUCENT, DataBuffer.TYPE_USHORT);
        }
        Packed(ColorSpace space) {
            super(space, 16, 0x7c00, 0x3e0, 31, 0x8000, false, TRANSLUCENT, DataBuffer.TYPE_USHORT);
        }
        public int getRed(int v) { return (v & getMask(0)) >>> 10; }
        public int getGreen(int v) { return (v & getMask(1)) >>> 5; }
        public int getBlue(int v) { return v & getMask(2); }
        public int getAlpha(int v) { return hasAlpha() ? v >>> 15 : 255; }
    }

    static void check(ColorModel m) {
        System.out.println(m.getPixelSize() + " " + m.getTransferType() + " " + m.getTransparency()
            + " " + m.hasAlpha() + " " + m.isAlphaPremultiplied() + " " + m.getNumComponents()
            + " " + m.getNumColorComponents() + " " + (m.getColorSpace() == rgb));
        int[] sizes = m.getComponentSize();
        if (sizes != null) sizes[0] = -1;
        System.out.println(Arrays.toString(m.getComponentSize()));
        try { System.out.println(Arrays.toString(m.getNormalizedComponents(new int[]{1,2,3,1}, 0, null, 0))); }
        catch (UnsupportedOperationException expected) { System.out.println("no normalization"); }
        try { System.out.println(m.getComponentSize(0)); }
        catch (NullPointerException expected) { System.out.println("no sizes"); }
        System.out.println(m.getRGB(0x85ab));
        if (m.getTransferType() == DataBuffer.TYPE_USHORT) {
            short[] pixel = {(short)0x85ab};
            System.out.println(m.getRGB(pixel) + " " + m.getBlue(pixel));
            try { m.getRGB(new short[2]); }
            catch (UnsupportedOperationException expected) { System.out.println("length"); }
        }
        if (m instanceof Packed) {
            Packed p = (Packed)m;
            int[] masks = p.getMasks();
            masks[0] = 0;
            SampleModel sm = p.createCompatibleSampleModel(3, 4);
            System.out.println(Arrays.toString(p.getMasks()) + " " + p.isCompatibleSampleModel(sm)
                + " " + Arrays.toString(sm.getSampleSize()));
        } else {
            ((Plain)m).fields();
        }
    }

    public static void main(String[] args) {
        for (int n : new int[]{8,16,24,33}) check(new Plain(n));
        int[] sizes = {9,7,42};
        Plain custom = new Plain(sizes, true, 3);
        sizes[0] = 0;
        check(custom);
        check(new Plain(new int[]{16}, false, 3));
        int[] masks = {0x7c00,0x3e0,31};
        Packed p = new Packed(rgb, masks, 0x8000);
        masks[0] = 0;
        check(p);
        check(new Packed(rgb));
        check(new Packed(rgb, new int[]{0xf800,0x7e0,31}, 0));
        for (int[] bad : new int[][]{{0}, {0,0}, {-1,7}, {8,8,-1}}) {
            try { new Plain(bad,true,3); }
            catch (IllegalArgumentException expected) { System.out.println("bad bits"); }
        }
        try { new Packed(gray); }
        catch (IllegalArgumentException expected) { System.out.println("bad space"); }
        try { new Packed(gray, new int[]{5}, 0); }
        catch (IllegalArgumentException expected) { System.out.println("bad mask"); }
        try { new Plain(0); }
        catch (IllegalArgumentException expected) { System.out.println("zero"); }
    }
}
