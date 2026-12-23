import java.awt.Color;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.image.BufferedImage;
import java.awt.font.FontRenderContext;
import java.awt.font.TextAttribute;
import java.awt.geom.AffineTransform;
import java.io.*;
import java.util.HashMap;
import java.util.Map;

public class FontSerialProbe {
    static final class Metrics extends FontMetrics {
        private static final long serialVersionUID = 1L;
        final int extra;

        Metrics(Font font, int extra) {
            super(font);
            this.extra = extra;
        }

        public int getAscent() { return font.getSize() + extra; }
    }

    static FontMetrics measure(Font font, int mode) {
        Graphics2D g = new BufferedImage(10, 10, BufferedImage.TYPE_INT_ARGB).createGraphics();
        try {
            if (mode > 0) g.scale(1.5, 2);
            g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, (mode & 1) != 0
                    ? RenderingHints.VALUE_TEXT_ANTIALIAS_ON : RenderingHints.VALUE_TEXT_ANTIALIAS_OFF);
            g.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, (mode & 2) != 0
                    ? RenderingHints.VALUE_FRACTIONALMETRICS_ON : RenderingHints.VALUE_FRACTIONALMETRICS_OFF);
            return g.getFontMetrics(font);
        } finally {
            g.dispose();
        }
    }

    static Font plain() {
        return new Font("Monospaced", Font.BOLD | Font.ITALIC, 17);
    }

    static Font styled() {
        Map<TextAttribute, Object> attrs = new HashMap<>();
        attrs.put(TextAttribute.TRACKING, 0.125f);
        attrs.put(TextAttribute.WEIGHT, TextAttribute.WEIGHT_SEMIBOLD);
        attrs.put(TextAttribute.POSTURE, -0.125f);
        attrs.put(TextAttribute.WIDTH, TextAttribute.WIDTH_CONDENSED);
        attrs.put(TextAttribute.KERNING, TextAttribute.KERNING_ON);
        attrs.put(TextAttribute.FOREGROUND, new Color(11, 42, 95));
        return plain().deriveFont(15.75f).deriveFont(AffineTransform.getTranslateInstance(2, -3)).deriveFont(attrs);
    }

    static Font cleared() {
        Map<TextAttribute, Object> off = new HashMap<>();
        off.put(TextAttribute.KERNING, 0);
        off.put(TextAttribute.UNDERLINE, -1);
        off.put(TextAttribute.STRIKETHROUGH, false);
        return plain().deriveFont(off);
    }

    static void compare(Font actual, Font reference) {
        if (!actual.getName().equals(reference.getName()) || actual.getSize() != reference.getSize()
                || actual.getSize2D() != reference.getSize2D() || actual.getStyle() != reference.getStyle()
                || !actual.getTransform().equals(reference.getTransform())
                || actual.hasLayoutAttributes() != reference.hasLayoutAttributes()
                || !actual.getAttributes().equals(reference.getAttributes()))
            throw new AssertionError("font state " + actual + " " + actual.getAttributes());
        FontRenderContext context = new FontRenderContext(null, true, true);
        if (!actual.getStringBounds("ABC", context).equals(reference.getStringBounds("ABC", context)))
            throw new AssertionError("font bounds");
        System.out.println(actual.getName() + " " + actual.getStyle() + " " + actual.getSize2D()
                + " " + actual.getTransform().getScaleX() + " " + actual.getTransform().getTranslateY()
                + " " + actual.getAttributes().get(TextAttribute.TRACKING)
                + " " + actual.getAttributes().get(TextAttribute.WEIGHT)
                + " " + actual.getAttributes().get(TextAttribute.POSTURE));
    }

    public static void main(String[] args) throws Exception {
        if ("write".equals(args[0])) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                Font font = plain();
                out.writeObject(font);
                out.writeObject(new Metrics(font, 3));
                out.writeObject(new Metrics(null, 0));
            }
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1] + ".styles"))) {
                Font font = styled();
                out.writeObject(font);
                out.writeObject(font);
                out.writeObject(plain().deriveFont(11.25f));
                out.writeObject(cleared());
                Font fractional = plain().deriveFont(13.75f);
                fractional.getAttributes();
                out.writeObject(fractional);
                out.writeObject(plain().deriveFont(new AffineTransform()));
                for (int mode = 0; mode < 4; mode++) {
                    FontMetrics metrics = measure(font, mode);
                    metrics.stringWidth("ABC");
                    out.writeObject(metrics);
                    out.writeObject(metrics);
                }
                compare(font, styled());
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                Font font = (Font) in.readObject();
                compare(font, plain());
                Metrics metrics = (Metrics) in.readObject();
                if (metrics.getFont() != font || metrics.getAscent() != 20
                        || ((Metrics) in.readObject()).getFont() != null)
                    throw new AssertionError("inherited metrics font");
            }
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1] + ".styles"))) {
                Font font = (Font) in.readObject();
                if (font != in.readObject()) throw new AssertionError("shared font");
                compare(font, styled());
                compare((Font) in.readObject(), plain().deriveFont(11.25f));
                Font reset = (Font) in.readObject();
                compare(reset, cleared());
                if (reset.hasLayoutAttributes() || !reset.getAttributes().containsKey(TextAttribute.UNDERLINE))
                    throw new AssertionError("defined defaults");
                Font fractional = (Font) in.readObject();
                if (fractional.deriveFont(Font.PLAIN).getSize2D() != 13.75f)
                    throw new AssertionError("fractional size after attribute serialization");
                Font identity = (Font) in.readObject();
                if (identity.hashCode() != plain().hashCode() || !identity.equals(plain()))
                    throw new AssertionError("identity transform");
                for (int mode = 0; mode < 4; mode++) {
                    FontMetrics metrics = (FontMetrics) in.readObject();
                    FontMetrics reference = measure(font, mode);
                    if (metrics != in.readObject() || metrics.getFont() != font
                            || !metrics.getFontRenderContext().equals(reference.getFontRenderContext())
                            || metrics.getHeight() != reference.getHeight()
                            || metrics.getMaxAdvance() != reference.getMaxAdvance()
                            || metrics.stringWidth("ABC") != reference.stringWidth("ABC"))
                        throw new AssertionError("graphics metrics mode " + mode + " " + metrics.getFontRenderContext().getTransform());
                }
            }
        }
    }
}
