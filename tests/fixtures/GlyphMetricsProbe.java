import java.awt.Rectangle;
import java.awt.font.GlyphMetrics;
import java.awt.geom.Rectangle2D;

public class GlyphMetricsProbe {
    private static void print(GlyphMetrics glyph) {
        Rectangle2D copy = glyph.getBounds2D();
        copy.setRect(0, 0, 0, 0);
        Rectangle2D box = glyph.getBounds2D();
        System.out.println((box instanceof Rectangle2D.Float) + " " + box.getX() + " " + box.getY()
                + " " + box.getWidth() + " " + box.getHeight());
        System.out.println(glyph.getAdvance() + " " + glyph.getAdvanceX() + " " + glyph.getAdvanceY()
                + " " + glyph.getLSB() + " " + glyph.getRSB());
        System.out.println(glyph.getType() + " " + glyph.isStandard() + " " + glyph.isLigature()
                + " " + glyph.isCombining() + " " + glyph.isComponent() + " " + glyph.isWhitespace());
    }

    public static void main(String[] args) {
        Rectangle2D box = new Rectangle2D.Double(-1.25, 2.125, 7.5, 11.75);
        GlyphMetrics horizontal = new GlyphMetrics(9.25f, box, GlyphMetrics.STANDARD);
        GlyphMetrics vertical = new GlyphMetrics(false, 1, 15, box, GlyphMetrics.LIGATURE);
        box.setRect(0, 0, 0, 0);
        print(horizontal);
        print(vertical);
        for (byte type : new byte[]{GlyphMetrics.COMBINING, GlyphMetrics.COMPONENT,
                GlyphMetrics.WHITESPACE, GlyphMetrics.WHITESPACE | GlyphMetrics.LIGATURE, -1}) {
            print(new GlyphMetrics(true, 6, -4, new Rectangle(2, -3, 8, 5), type));
        }
        try {
            new GlyphMetrics(5, null, GlyphMetrics.STANDARD);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null bounds");
        }
    }
}
