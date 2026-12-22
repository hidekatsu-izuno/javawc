import java.awt.Font;
import java.awt.font.*;
import java.awt.geom.Rectangle2D;
import java.text.StringCharacterIterator;

public class FontMeasureProbe {
    static void bounds(Rectangle2D b) {
        System.out.println(b.getX()+" "+b.getY()+" "+b.getWidth()+" "+b.getHeight());
    }
    public static void main(String[] args) throws Exception {
        Font f = Font.createFont(0, FontMeasureProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(16f);
        FontRenderContext frc = new FontRenderContext(null,true,true);
        String s = "ABCdef";
        java.awt.Graphics2D graphics = new java.awt.image.BufferedImage(1, 1,
                java.awt.image.BufferedImage.TYPE_INT_ARGB).createGraphics();
        graphics.setRenderingHint(java.awt.RenderingHints.KEY_FRACTIONALMETRICS,
                java.awt.RenderingHints.VALUE_FRACTIONALMETRICS_ON);
        java.awt.FontMetrics metrics = graphics.getFontMetrics(f);
        System.out.println(metrics.getMaxAdvance());
        bounds(metrics.getMaxCharBounds(graphics));
        bounds(metrics.getStringBounds(s, graphics));
        bounds(metrics.getStringBounds("", graphics));
        bounds(metrics.getStringBounds(s, 1, 4, graphics));
        bounds(metrics.getStringBounds(s.toCharArray(), 1, 4, graphics));
        StringCharacterIterator chars = new StringCharacterIterator(s, 1, 5, 2);
        bounds(metrics.getStringBounds(chars, 1, 4, graphics));
        System.out.println(chars.getIndex());
        bounds(metrics.getStringBounds(chars, 2, 2, graphics));
        System.out.println(chars.getIndex());
        graphics.dispose();
        for (Font variant : new Font[] {
                f.deriveFont(java.util.Map.of(TextAttribute.WIDTH, 0.75f)),
                f.deriveFont(java.util.Map.of(TextAttribute.SUPERSCRIPT, 1)),
                f.deriveFont(java.util.Map.of(TextAttribute.SUPERSCRIPT, -1)),
                f.deriveFont(java.util.Map.of(TextAttribute.SUPERSCRIPT, 2)),
                f.deriveFont(java.awt.geom.AffineTransform.getScaleInstance(2, 3)),
                f.deriveFont(java.awt.geom.AffineTransform.getTranslateInstance(4, 7)),
                f.deriveFont(java.awt.geom.AffineTransform.getRotateInstance(Math.PI/2))}) {
            for (FontRenderContext context : new FontRenderContext[] {frc, new FontRenderContext(null,true,false)}) {
                bounds(variant.getStringBounds(s, context));
                bounds(variant.getMaxCharBounds(context));
                LineMetrics lm = variant.getLineMetrics(s, context);
                System.out.println(lm.getAscent() + " " + lm.getDescent());
                GlyphVector gv = variant.createGlyphVector(context,s);
                System.out.println(gv.getGlyphPosition(s.length()).getX() + " " + gv.getGlyphPosition(s.length()).getY());
                TextLayout layout = new TextLayout(s, variant, context);
                System.out.println(Math.round(layout.getAdvance() * 1000) + " " +
                        Math.round(layout.getAscent() * 1000) + " " + Math.round(layout.getDescent() * 1000));
                bounds(gv.getLogicalBounds());
                gv.performDefaultLayout();
                System.out.println(gv.getGlyphPosition(0).getX() + " " + gv.getGlyphPosition(0).getY());
            }
        }
        bounds(f.getStringBounds(s,frc));
        bounds(f.getStringBounds(s,1,4,frc));
        bounds(f.getStringBounds(s.toCharArray(),1,4,frc));
        bounds(f.getStringBounds(new StringCharacterIterator(s),1,4,frc));
        System.out.println(f.getMaxCharBounds(frc).getWidth() > 0);
        for (String text : new String[]{s, "a\u05d0", "X\uffff", "\ud83d\ude00X"}) {
            System.out.println(Font.textRequiresLayout(text.toCharArray(),0,text.length()));
            System.out.println(f.canDisplayUpTo(text));
            System.out.println(f.canDisplayUpTo(text.toCharArray(),0,text.length()));
            System.out.println(f.canDisplayUpTo(new StringCharacterIterator(text),0,text.length()));
        }
        char[] sample = {0x0300, 0x0700, 0x11fe, 0x11ff, 0x200d, 0x200e, 0x202a, 0xd800};
        for (int i = 0; i < sample.length; i++)
            System.out.println(Font.textRequiresLayout(sample, i, i+1));
        System.out.println(Font.textRequiresLayout(sample, 2, 1));
        GlyphVector v = f.createGlyphVector(frc,new StringCharacterIterator(s));
        GlyphVector w = f.createGlyphVector(frc,v.getGlyphCodes(0,v.getNumGlyphs(),null));
        System.out.println(w.getNumGlyphs());
        System.out.println(w.getGlyphCode(2));
        System.out.println(w.getGlyphPosition(3).getX());
    }
}
