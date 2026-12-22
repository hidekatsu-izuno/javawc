import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.font.FontRenderContext;
import java.awt.font.GlyphVector;
import java.awt.geom.AffineTransform;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;

public class GlyphVectorProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    public static void main(String[] args) {
        Font font = new Font("Dialog", Font.PLAIN, 20);
        FontRenderContext context = new FontRenderContext(null, true, true);
        GlyphVector g = font.createGlyphVector(context, "A ");
        GlyphVector copy = font.createGlyphVector(context, "A ");
        check(g.equals(copy) && !g.equals((GlyphVector)null));
        Object object = g;
        check(object.equals(copy) && !object.equals(null) && !object.equals("A "));
        check(object.hashCode() == copy.hashCode() && object.hashCode() == (font.hashCode() ^ 2));
        check(!object.equals(font.createGlyphVector(context, "B ")));
        check(!object.equals(font.deriveFont(24f).createGlyphVector(context, "A ")));
        check(g.getLayoutFlags() == 0 && g.getGlyphTransform(0) == null);
        Rectangle2D visual = g.getVisualBounds();
        check(visual.getWidth() > 0 && g.getLogicalBounds().getWidth() > visual.getWidth());
        check(g.getGlyphLogicalBounds(1).getBounds2D().getWidth() > 0);
        check(g.getGlyphVisualBounds(1).getBounds2D().getWidth() == 0);
        check(g.getPixelBounds(null, 0, 0).width > 0);
        check(g.getGlyphPixelBounds(0, context, 0, 0).width > 0);
        double origin = g.getOutline().getBounds2D().getX();
        check(Math.abs(g.getOutline(5, 4).getBounds2D().getX() - origin - 5) < .01);
        check(Math.abs(g.getGlyphOutline(0, 3, 2).getBounds2D().getX() - origin - 3) < .01);
        g.setGlyphPosition(0, new Point2D.Double(3, 4));
        g.setGlyphPosition(2, new Point2D.Float(25, 5));
        check(g.getGlyphPosition(2).getY() == 5 && !g.equals(copy));
        check(!object.equals(copy) && object.hashCode() == copy.hashCode());
        check(g.getLayoutFlags() == GlyphVector.FLAG_HAS_POSITION_ADJUSTMENTS);
        AffineTransform tx = AffineTransform.getTranslateInstance(20, 1);
        g.setGlyphTransform(0, tx);
        tx.setToIdentity();
        check(g.getGlyphTransform(0).getTranslateX() == 20);
        check((g.getLayoutFlags() & GlyphVector.FLAG_HAS_TRANSFORMS) != 0);
        check(Math.abs(g.getGlyphOutline(0).getBounds2D().getX() - origin - 23) < .01);
        BufferedImage image = new BufferedImage(64, 36, BufferedImage.TYPE_INT_ARGB);
        Graphics2D graphics = image.createGraphics();
        graphics.drawGlyphVector(g, 0, 20);
        graphics.dispose();
        int ink = 0;
        for (int y = 0; y < 36; y++) {
            for (int x = 0; x < 64; x++) {
                if (image.getRGB(x, y) != 0) {
                    check(x >= 20);
                    ink++;
                }
            }
        }
        check(ink != 0);
        g.setGlyphTransform(0, null);
        g.performDefaultLayout();
        check(g.getLayoutFlags() == 0 && g.equals(copy) && object.equals(copy));
        g.setGlyphTransform(0, AffineTransform.getScaleInstance(2, 1));
        check(!object.equals(copy));
        // OpenJDK 25.0.2 reads indices[5] when both vectors have a transform.
        // Compare six glyphs on both runtimes and exercise the short case on JavaWC.
        GlyphVector left = font.createGlyphVector(context, "ABCDEF");
        GlyphVector right = font.createGlyphVector(context, "ABCDEF");
        left.setGlyphTransform(0, AffineTransform.getScaleInstance(2, 1));
        right.setGlyphTransform(0, AffineTransform.getScaleInstance(2, 1));
        check(left.equals((Object)right) && left.equals(right));
        if (args.length > 0) {
            copy.setGlyphTransform(0, AffineTransform.getScaleInstance(2, 1));
            check(object.equals(copy) && g.equals(copy));
            copy.setGlyphTransform(0, AffineTransform.getScaleInstance(3, 1));
            check(!object.equals(copy) && !g.equals(copy));
        }
        try {
            g.setGlyphPosition(3, new Point2D.Float());
            throw new AssertionError();
        } catch (IndexOutOfBoundsException expected) {}
        try {
            g.getGlyphTransform(-1);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException expected) {}
        System.out.println("glyph vector");
    }
}
