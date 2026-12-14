import java.awt.font.FontRenderContext;
import java.awt.geom.AffineTransform;

import static java.awt.RenderingHints.*;

public class FontRenderContextProbe {
    static final class Custom extends FontRenderContext {
        public boolean isAntiAliased() { return true; }
    }

    static void inspect(FontRenderContext context) {
        System.out.println(context.isTransformed() + ":" + context.getTransformType()
                + ":" + context.isAntiAliased() + ":" + context.usesFractionalMetrics());
    }

    public static void main(String[] args) {
        FontRenderContext plain = new FontRenderContext(null, true, false);
        FontRenderContext second = new FontRenderContext(new AffineTransform(),
                VALUE_TEXT_ANTIALIAS_ON, VALUE_FRACTIONALMETRICS_OFF);
        inspect(plain);
        System.out.println(plain.getAntiAliasingHint() == VALUE_TEXT_ANTIALIAS_ON);
        System.out.println(plain.getFractionalMetricsHint() == VALUE_FRACTIONALMETRICS_OFF);
        System.out.println(plain.equals(second) + ":" + second.equals((Object) plain)
                + ":" + (plain.hashCode() == second.hashCode()));
        System.out.println(plain.equals(null) + ":" + plain.equals("unknown"));
        System.out.println(plain.getTransform() != plain.getTransform());
        AffineTransform transform = new AffineTransform(2., 0., 0., 3., 4., 5.);
        FontRenderContext scaled = new FontRenderContext(transform, true, false);
        FontRenderContext copy = new FontRenderContext(scaled.getTransform(),
                VALUE_TEXT_ANTIALIAS_ON, VALUE_FRACTIONALMETRICS_OFF);
        transform.setToIdentity();
        scaled.getTransform().setToIdentity();
        inspect(scaled);
        System.out.println(scaled.getTransform().getScaleX() + ":" + scaled.getTransform().getTranslateY());
        System.out.println(scaled.equals(plain) + ":" + scaled.equals(copy)
                + ":" + (scaled.hashCode() == copy.hashCode()));
        for (Object hint : new Object[] {VALUE_TEXT_ANTIALIAS_DEFAULT, VALUE_TEXT_ANTIALIAS_OFF,
                VALUE_TEXT_ANTIALIAS_ON, VALUE_TEXT_ANTIALIAS_GASP, VALUE_TEXT_ANTIALIAS_LCD_HRGB,
                VALUE_TEXT_ANTIALIAS_LCD_HBGR, VALUE_TEXT_ANTIALIAS_LCD_VRGB,
                VALUE_TEXT_ANTIALIAS_LCD_VBGR}) {
            FontRenderContext c = new FontRenderContext(null, hint, VALUE_FRACTIONALMETRICS_DEFAULT);
            inspect(c);
            System.out.println(c.getAntiAliasingHint() == hint);
            System.out.println(c.getFractionalMetricsHint() == VALUE_FRACTIONALMETRICS_DEFAULT);
        }
        for (Object hint : new Object[]{null, VALUE_ANTIALIAS_ON, VALUE_FRACTIONALMETRICS_ON}) {
            try {
                new FontRenderContext(null, hint, VALUE_FRACTIONALMETRICS_ON);
            } catch (IllegalArgumentException expected) {
                System.out.println("bad AA hint");
            }
        }
        try {
            new FontRenderContext(null, VALUE_TEXT_ANTIALIAS_GASP, VALUE_TEXT_ANTIALIAS_OFF);
        } catch (IllegalArgumentException expected) {
            System.out.println("bad FM hint");
        }
        FontRenderContext custom = new Custom();
        System.out.println(custom.getAntiAliasingHint() == VALUE_TEXT_ANTIALIAS_ON);
        System.out.println(custom.equals(plain) + ":" + (custom.hashCode() == plain.hashCode()));
    }
}
