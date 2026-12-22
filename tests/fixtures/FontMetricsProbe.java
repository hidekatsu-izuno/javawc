import java.awt.*;
import java.awt.image.BufferedImage;
import java.text.StringCharacterIterator;

public class FontMetricsProbe {
    static class Fixed extends FontMetrics {
        Fixed(Font font) { super(font); }
        public int getLeading() { return 2; }
        public int getDescent() { return 3; }
        public int[] getWidths() {
            int[] result = new int[256];
            result['A'] = 7;
            return result;
        }
        public int charsWidth(char[] chars, int off, int len) { return len * 6; }
        Font stored() { return font; }
    }
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }
    public static void main(String[] args) {
        Font font = new Font("Dialog", Font.PLAIN, 13);
        Fixed fixed = new Fixed(font);
        check(fixed.getFont() == font && fixed.stored() == font);
        System.out.println(fixed.getHeight() + ":" + fixed.getMaxAscent() + ":" +
                fixed.getMaxDescent() + ":" + fixed.getMaxDecent() + ":" + fixed.getMaxAdvance());
        System.out.println(fixed.charWidth('A') + ":" + fixed.charWidth(65) + ":" +
                fixed.charWidth(0x1f604) + ":" + fixed.charWidth(-1));
        System.out.println(fixed.stringWidth("ABC") + ":" + fixed.bytesWidth(new byte[]{66,-1,67}, 1, 2));
        check(!fixed.getFontRenderContext().isAntiAliased());
        check(!fixed.getFontRenderContext().usesFractionalMetrics());
        check(fixed.toString().endsWith("ascent=13, descent=3, height=18]"));

        Graphics2D g = new BufferedImage(20, 20, BufferedImage.TYPE_INT_ARGB).createGraphics();
        g.setFont(font);
        FontMetrics fm = g.getFontMetrics();
        // Bounds follow Font and the supplied graphics context, even if
        // the FontMetrics subclass overrides integer advance methods.
        check(fixed.getStringBounds("abc", g).equals(font.getStringBounds("abc", g.getFontRenderContext())));
        check(fixed.getMaxCharBounds(g).equals(font.getMaxCharBounds(g.getFontRenderContext())));
        check(fm.getFont() == font && g.getFontMetrics(font).getFont() == font);
        check(fm.getAscent() > 0 && fm.getDescent() >= 0 && fm.getHeight() > 0);
        check(fm.getMaxAdvance() > 0);
        check(fm.stringWidth("") == 0 && fm.stringWidth("Test") > 0);
        check(fm.stringWidth("A") == fm.charWidth('A'));
        check(fm.getWidths()[65] == fm.charWidth(65));
        check(fm.charsWidth("abc".toCharArray(), 1, 1) == fm.stringWidth("b"));
        check(fm.getStringBounds("abc",g).getWidth() > 0);
        check(fm.getStringBounds("abc",1,2,g).getWidth() > 0);
        check(fm.getStringBounds("abc".toCharArray(),1,2,g).getWidth() > 0);
        StringCharacterIterator it = new StringCharacterIterator("abc");
        check(fm.getStringBounds(it,1,2,g).getWidth() > 0);
        check(fm.getMaxCharBounds(g).getWidth() > 0);
        check(fm.getLineMetrics("text",null).getNumChars() == 4);
        check(fm.getLineMetrics("text",1,3,g).getNumChars() == 2);
        check(fm.getLineMetrics("abc".toCharArray(),1,2,g).getNumChars() == 1);
        check(fm.getLineMetrics(it,0,3,g).getNumChars() == 3);
        System.out.println(fm.hasUniformLineMetrics());
        g.dispose();
    }
}
