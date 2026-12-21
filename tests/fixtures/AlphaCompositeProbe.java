import java.awt.*;
import java.awt.image.*;

public class AlphaCompositeProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static void invalid(int rule, float alpha) {
        try {
            AlphaComposite.getInstance(rule, alpha);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
    }

    static void blend(Composite composite, int src, int dst) {
        BufferedImage s = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        BufferedImage d = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        BufferedImage out = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        s.setRGB(1, 1, src);
        d.setRGB(1, 1, dst);
        CompositeContext context = composite.createContext(s.getColorModel(), d.getColorModel(), null);
        context.compose(s.getRaster(), d.getRaster(), out.getRaster());
        context.dispose();
        System.out.println(out.getRGB(1, 1));
    }

    public static void main(String[] args) {
        AlphaComposite[] values = {AlphaComposite.Clear, AlphaComposite.Src, AlphaComposite.SrcOver,
            AlphaComposite.DstOver, AlphaComposite.SrcIn, AlphaComposite.DstIn, AlphaComposite.SrcOut,
            AlphaComposite.DstOut, AlphaComposite.Dst, AlphaComposite.SrcAtop, AlphaComposite.DstAtop,
            AlphaComposite.Xor};
        for (int i = 0; i < values.length; ++i) {
            int rule = i + 1;
            AlphaComposite comp = values[i];
            check(comp.getRule() == rule && comp.getAlpha() == 1f);
            check(comp == AlphaComposite.getInstance(rule) && comp == AlphaComposite.getInstance(rule, 1f));
            check(comp == comp.derive(rule) && comp == comp.derive(1f));
            AlphaComposite half = comp.derive(.5f);
            check(half.equals(AlphaComposite.getInstance(rule, .5f)) && half.derive(1f) == comp);
            check(half.derive(AlphaComposite.SRC).equals(AlphaComposite.Src.derive(.5f)));
            check(!comp.equals(half) && !half.equals(null) && !comp.equals("other"));
            System.out.println(half.hashCode());
            blend(comp, 0x80ff0000, 0x800000ff);
            blend(half, 0xffff0000, 0xff0000ff);
        }
        invalid(0, 1);
        invalid(13, Float.NaN);
        invalid(1, -1);
        invalid(2, 1.5f);
        invalid(3, Float.NaN);
        try {
            AlphaComposite.Clear.createContext(null, null, null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
