import java.awt.Font;
import java.awt.font.TextAttribute;
import java.awt.geom.AffineTransform;
import java.util.Collections;
import java.util.HashMap;

public class FontDeriveProbe {
    static Font plain() {
        return new Font("Dialog", Font.PLAIN, 17);
    }

    static void inspect(Font f) {
        System.out.println(f.getStyle() + " " + f.getSize() + " " + f.getSize2D() + " "
                + f.isTransformed() + " " + f.equals(f) + " " + f.hashCode());
    }

    static void reset(Font font) {
        Font original = plain();
        inspect(font);
        if (!font.equals(original) || !original.equals(font) || original.hashCode() != font.hashCode()
                || font.isTransformed() || font.getAttributes().get(TextAttribute.TRANSFORM) != null)
            throw new AssertionError("identity transform");
        HashMap<Font, String> lookup = new HashMap<>();
        lookup.put(original, "plain");
        if (!"plain".equals(lookup.get(font))) throw new AssertionError("font key");
    }

    public static void main(String[] args) {
        AffineTransform identity = new AffineTransform();
        reset(plain().deriveFont(identity));
        Font scale = plain().deriveFont(AffineTransform.getScaleInstance(2, 1));
        reset(scale.deriveFont(identity));
        reset(scale.deriveFont(Font.PLAIN, identity));
        Font cancel = scale.deriveFont(Collections.singletonMap(TextAttribute.WIDTH, 0.5f));
        inspect(cancel);
        if (!cancel.isTransformed() || !cancel.getTransform().isIdentity() || cancel.equals(plain()))
            throw new AssertionError("compensating width");
        for (int style : new int[] {0, 1, 3, 5, -1}) {
            Font fractional = plain().deriveFont(13.75f);
            inspect(fractional.deriveFont(style));
            inspect(fractional.deriveFont(style, 12.25f));
            fractional.getAttributes();
            inspect(fractional.deriveFont(style));
            inspect(fractional.deriveFont(style, 12.25f));
            inspect(plain().deriveFont(style, identity));
        }
        for (float size : new float[] {-2.25f, 0f, 0.49999997f, 13.5f, Float.NaN}) {
            Font source = plain();
            inspect(source.deriveFont(size));
            source.getAttributes();
            inspect(source.deriveFont(size));
            inspect(source.deriveFont(Font.BOLD, size));
        }
        Font invalid = new Font("", Font.PLAIN, -1);
        System.out.println(invalid.getAttributes().get(TextAttribute.FAMILY) + " "
                + invalid.getAttributes().get(TextAttribute.SIZE));
        System.out.println(invalid.deriveFont(Font.BOLD).getName());
        inspect(invalid.deriveFont(Font.BOLD));
        Font first = plain().deriveFont(12.75f);
        Font second = plain().deriveFont(12.75f);
        second.getAttributes();
        if (!first.equals(second)) throw new AssertionError("lazy attributes");
        inspect(first.deriveFont(Font.ITALIC));
    }
}
