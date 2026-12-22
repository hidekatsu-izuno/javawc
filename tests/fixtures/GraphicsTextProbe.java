import java.awt.*;
import java.awt.font.TextAttribute;
import java.awt.font.TextLayout;
import java.awt.image.BufferedImage;
import java.text.AttributedCharacterIterator;
import java.text.AttributedString;

public class GraphicsTextProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static void compare(BufferedImage a, BufferedImage b) {
        boolean ink = false;
        for (int y = 0; y < a.getHeight(); y++) {
            for (int x = 0; x < a.getWidth(); x++) {
                int pixel = a.getRGB(x, y);
                check(pixel == b.getRGB(x, y));
                ink |= pixel != 0;
                a.setRGB(x, y, 0);
                b.setRGB(x, y, 0);
            }
        }
        check(ink);
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) {
        BufferedImage a = new BufferedImage(80, 30, BufferedImage.TYPE_INT_ARGB);
        BufferedImage b = new BufferedImage(80, 30, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = a.createGraphics();
        Graphics2D ref = b.createGraphics();
        Graphics base = g;
        Font font = new Font("Dialog", Font.PLAIN, 14);
        g.setFont(font);
        ref.setFont(font);
        g.setColor(Color.RED);
        ref.setColor(Color.RED);
        check(base.toString().equals(g.getClass().getName() + "[font=" + font + ",color=" + Color.RED + "]"));
        base.drawChars("_Hello_".toCharArray(), 1, 5, 3, 19);
        ref.drawString("Hello", 3, 19);
        compare(a, b);
        base.drawBytes(new byte[]{0, 65, (byte) 0xe9, 66, 0}, 1, 3, 3, 19);
        ref.drawString("A\u00e9B", 3, 19);
        compare(a, b);
        base.drawString(new AttributedString("").getIterator(), 0, 19);
        AttributedString words = new AttributedString("World");
        words.addAttribute(TextAttribute.FONT, new Font("Serif", Font.BOLD, 16));
        words.addAttribute(TextAttribute.FOREGROUND, Color.BLUE);
        TextLayout layout = new TextLayout(words.getIterator(), ref.getFontRenderContext());
        base.drawString(words.getIterator(), 4, 20);
        layout.draw(ref, 4, 20);
        compare(a, b);
        g.drawString(words.getIterator(), 4.5f, 20f);
        layout.draw(ref, 4.5f, 20f);
        compare(a, b);
        check(g.getFont() == font && g.getColor() == Color.RED);
        try {
            base.drawChars(new char[1], Integer.MAX_VALUE, 2, 0, 0);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {}
        try {
            base.drawBytes(new byte[1], 0, -1, 0, 0);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {}
        try {
            g.drawString((AttributedCharacterIterator) null, 0f, 0f);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        for (Font transformed : new Font[] {
                font.deriveFont(java.util.Collections.singletonMap(TextAttribute.WIDTH, 0.75f)),
                font.deriveFont(java.util.Collections.singletonMap(TextAttribute.SUPERSCRIPT, 1)),
                font.deriveFont(java.awt.geom.AffineTransform.getScaleInstance(1.25, 1.25)),
                font.deriveFont(java.awt.geom.AffineTransform.getScaleInstance(1.5, 1.0))}) {
            g.setFont(transformed);
            g.drawString("ABC", 3, 20);
            ref.drawGlyphVector(transformed.createGlyphVector(ref.getFontRenderContext(), "ABC"), 3, 20);
            compare(a, b);
        }
        base.finalize();
        g.fillRect(0, 0, 1, 1);
        check(a.getRGB(0, 0) == Color.RED.getRGB());
        g.dispose();
        ref.dispose();
        System.out.println("graphics text");
    }
}
