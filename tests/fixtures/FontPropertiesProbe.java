import java.awt.Font;
import java.awt.geom.AffineTransform;
import java.awt.font.TextAttribute;
import java.util.*;

public class FontPropertiesProbe extends Font {
    FontPropertiesProbe(Font base) { super(base); }

    static void inspect(Font f) {
        AffineTransform tx = f.getTransform();
        System.out.println(f.getAttributes().get(TextAttribute.WIDTH) + " " +
                f.getAttributes().get(TextAttribute.SUPERSCRIPT) + " " +
                f.hasLayoutAttributes() + " " + f.isTransformed() + " " +
                Math.round(tx.getScaleX() * 1000000) + " " +
                Math.round(tx.getScaleY() * 1000000) + " " +
                Math.round(tx.getTranslateY() * 1000000));
    }

    static void style(Font f) {
        System.out.println(f.getStyle() + " " + f.getAttributes().get(TextAttribute.WEIGHT)
                + " " + f.getAttributes().get(TextAttribute.POSTURE) + " " + f.hasLayoutAttributes());
    }

    public static void main(String[] args) {
        for (String spec : new String[]{null, "Dialog", "Dialog-BOLD-24", "Serif italic 18", "SansSerif-bolditalic-9", "Monospaced-15"}) {
            Font f = Font.decode(spec);
            System.out.println(f);
            System.out.println(f.getFamily(Locale.US));
            System.out.println(f.getFontName(Locale.US));
            System.out.println(f.getPSName());
            System.out.println(f.hashCode());
            FontPropertiesProbe copy = new FontPropertiesProbe(f);
            if (!copy.equals(f) || copy.size != f.getSize() || copy.style != f.getStyle() ||
                    copy.pointSize != f.getSize2D() || !copy.name.equals(f.getName())) throw new AssertionError();
        }
        Font f = new Font("Dialog", Font.PLAIN, 12);
        for (float value : new float[]{-2, -1, -0.5f, 0, 0.2f, 0.5f, 1, 1.25f, 2, 2.75f, 10, Float.NaN}) {
            Map<TextAttribute, Object> selection = new HashMap<>();
            selection.put(TextAttribute.WEIGHT, value);
            selection.put(TextAttribute.POSTURE, value);
            Font custom = f.deriveFont(selection);
            style(custom);
            style(custom.deriveFont(14f));
            style(custom.deriveFont(Font.BOLD | Font.ITALIC));
            style(custom.deriveFont(Collections.singletonMap(TextAttribute.WIDTH, TextAttribute.WIDTH_CONDENSED)));
            System.out.println(custom.equals(f) + " " + custom.equals(new FontPropertiesProbe(custom)));
        }
        System.out.println(f.deriveFont(Font.BOLD));
        System.out.println(f.deriveFont(Font.ITALIC, 14.5f).getSize());
        AffineTransform t = AffineTransform.getScaleInstance(2, 3);
        Font transformed = f.deriveFont(t);
        t.setToIdentity();
        if (!transformed.isTransformed() || transformed.getTransform().getScaleX() != 2)
            throw new AssertionError();
        Map<TextAttribute,Object> attrs = new HashMap<>();
        attrs.put(TextAttribute.FAMILY,"Serif");
        attrs.put(TextAttribute.WEIGHT,TextAttribute.WEIGHT_BOLD);
        attrs.put(TextAttribute.SIZE,17.5f);
        Font a = Font.getFont(attrs);
        System.out.println(a);
        System.out.println(a.getAttributes().get(TextAttribute.FAMILY));
        System.out.println(a.getAttributes().get(TextAttribute.SIZE));
        System.out.println(a.getAvailableAttributes().length);
        System.out.println(a.equals(new Font(attrs)));
        attrs.put(TextAttribute.FONT, f);
        System.out.println(Font.getFont(attrs) == f);
        System.out.println(Font.getFont("javawc.missing.font", f) == f);
        attrs.clear();
        attrs.put(TextAttribute.KERNING, TextAttribute.KERNING_ON);
        Font kerned = f.deriveFont(attrs);
        attrs.clear();
        System.out.println(kerned.hasLayoutAttributes());
        System.out.println(kerned.equals(f));
        System.out.println(kerned.getAttributes().get(TextAttribute.KERNING));
        System.out.println(kerned.deriveFont(16f).hasLayoutAttributes());
        System.out.println(transformed.getAttributes().get(TextAttribute.TRANSFORM) != null);
        attrs.put(TextAttribute.WIDTH, TextAttribute.WIDTH_CONDENSED);
        Font narrow = f.deriveFont(attrs);
        inspect(narrow);
        attrs.put(TextAttribute.SUPERSCRIPT, TextAttribute.SUPERSCRIPT_SUPER);
        Font raised = transformed.deriveFont(attrs);
        inspect(raised);
        inspect(raised.deriveFont(24f));
        inspect(raised.deriveFont(new AffineTransform()));
        attrs.clear();
        attrs.put(TextAttribute.WIDTH, TextAttribute.WIDTH_REGULAR);
        attrs.put(TextAttribute.SUPERSCRIPT, 0);
        inspect(raised.deriveFont(attrs));
        for (int level : new int[] {-8, -7, -2, -1, 1, 2, 3, 4, 5, 6, 7, 8}) {
            attrs.put(TextAttribute.SUPERSCRIPT, level);
            inspect(f.deriveFont(attrs));
        }
        attrs.clear();
        for (float width : new float[] {0f, -1f, 0.125f, 1f, 2f, 10f, 11f}) {
            attrs.put(TextAttribute.WIDTH, width);
            inspect(new Font(attrs));
        }
    }
}
