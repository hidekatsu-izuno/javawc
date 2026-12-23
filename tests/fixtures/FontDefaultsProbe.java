import java.awt.Color;
import java.awt.Font;
import java.awt.font.TextAttribute;
import java.awt.geom.AffineTransform;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import static java.awt.font.TextAttribute.*;

public class FontDefaultsProbe {
    static final Font BASE = new Font("Serif", Font.BOLD | Font.ITALIC, 18);

    static void show(TextAttribute key, Font f) {
        Map<TextAttribute, ?> attrs = f.getAttributes();
        System.out.println(key + " " + attrs.containsKey(key) + " " + attrs.get(key) + " "
                + f.hasLayoutAttributes() + " " + f.equals(BASE) + " " + f.getStyle());
    }

    static void vary(TextAttribute key, Object initial, Object... replacements) {
        Font active = BASE.deriveFont(Collections.singletonMap(key, initial));
        show(key, active);
        for (Object value : replacements) {
            Font next = active.deriveFont(Collections.singletonMap(key, value));
            show(key, next);
            if (!next.equals(next.deriveFont(18f))) throw new AssertionError(key);
        }
    }

    public static void main(String[] args) {
        show(FAMILY, new Font("Default", Font.PLAIN, 12));
        show(SIZE, new Font("Default", Font.PLAIN, 12));
        vary(TRACKING, 0.25f, -1, 0, 10, 10.1, -1.1, Float.NaN, "bad", null);
        vary(JUSTIFICATION, 0.75f, -1, 0.25, 1, 2, null);
        vary(KERNING, 1, 0, 2, 257, 1.0f, false, null);
        vary(LIGATURES, 1, 0, 2, -1, null);
        vary(BIDI_EMBEDDING, 1, -62, -61, 0, 61, 62, null);
        vary(RUN_DIRECTION, RUN_DIRECTION_RTL, false, 0, 1, -1, -2, null);
        vary(UNDERLINE, 0, 5, -1, 6, 256, true, null);
        vary(INPUT_METHOD_UNDERLINE, 2, 4, -1, 6, null);
        vary(STRIKETHROUGH, true, false, 1, null);
        vary(SWAP_COLORS, true, false, null);
        vary(FOREGROUND, Color.BLUE, 1, null);
        vary(BACKGROUND, Color.YELLOW, null, "bad");
        vary(WIDTH, 0.75f, 1, 0.4f, null);
        vary(SUPERSCRIPT, 1, 0, 257, 2.0, null);
        vary(WEIGHT, WEIGHT_LIGHT, 2, 1, "bad", null);
        vary(POSTURE, -0.1f, 0, 0.2f, "bad", null);
        Font scaled = BASE.deriveFont(AffineTransform.getScaleInstance(2, 2));
        for (Object tx : new Object[]{null, "bad", new AffineTransform()}) {
            Font reset = scaled.deriveFont(Collections.singletonMap(TRANSFORM, tx));
            if (reset.isTransformed() || !reset.equals(BASE)) throw new AssertionError("transform");
        }
        for (Object family : new Object[]{"  Dialog  ", "   ", null, 1}) {
            System.out.println(BASE.deriveFont(Collections.singletonMap(FAMILY, family)).getName());
        }
        for (Object size : new Object[]{14.5, -1f, Float.NaN, "bad", null}) {
            System.out.println(BASE.deriveFont(Collections.singletonMap(SIZE, size)).getSize2D());
        }
        Map<TextAttribute, Object> attrs = new HashMap<>();
        attrs.put(FONT, BASE);
        attrs.put(KERNING, KERNING_ON);
        attrs.put(LIGATURES, LIGATURES_ON);
        attrs.put(TRACKING, 0.125f);
        Font combined = Font.getFont(attrs);
        show(KERNING, combined);
        show(LIGATURES, combined);
        show(TRACKING, combined);
    }
}
