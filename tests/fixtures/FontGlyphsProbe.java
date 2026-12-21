import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.awt.font.GlyphVector;
import java.awt.font.GlyphMetrics;
import java.awt.geom.Rectangle2D;
import java.io.InputStream;

public class FontGlyphsProbe {
    static void strike(Font font, FontRenderContext context) {
        GlyphVector glyphs = font.createGlyphVector(context, "Aj ");
        for (int i = 0; i < glyphs.getNumGlyphs(); ++i) {
            GlyphMetrics m = glyphs.getGlyphMetrics(i);
            Rectangle2D b = m.getBounds2D();
            System.out.println("metric " + m.getAdvanceX() + " " + m.getAdvanceY() + " "
                    + m.getLSB() + " " + m.getRSB() + " " + m.getType() + " "
                    + (int)(64 * b.getX()) + " " + (int)(64 * b.getY()) + " "
                    + (int)(64 * b.getWidth()) + " " + (int)(64 * b.getHeight()) + " "
                    + (glyphs.getGlyphJustificationInfo(i) == null));
        }
        try {
            glyphs.getGlyphMetrics(-1);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException e) {
            System.out.println(e.toString());
        }
        try {
            glyphs.getGlyphJustificationInfo(glyphs.getNumGlyphs());
            throw new AssertionError();
        } catch (IndexOutOfBoundsException e) {
            System.out.println(e.toString());
        }
    }

    static void inspect(Font font, FontRenderContext context, GlyphVector glyphs) {
        int count = glyphs.getNumGlyphs();
        System.out.println("glyphs " + count + " " + (glyphs.getFont() == font)
                + " " + (glyphs.getFontRenderContext() == context));
        int[] codes = glyphs.getGlyphCodes(0, count, null);
        int[] indices = new int[count + 1];
        indices[count] = -1;
        if (glyphs.getGlyphCharIndices(0, count, indices) != indices || indices[count] != -1)
            throw new AssertionError();
        float[] positions = glyphs.getGlyphPositions(0, count + 1, null);
        if (codes.length != count || positions.length != 2 * (count + 1)) throw new AssertionError();
        for (int i = 0; i <= count; i++) {
            if (positions[i * 2] != glyphs.getGlyphPosition(i).getX() ||
                    positions[i * 2 + 1] != glyphs.getGlyphPosition(i).getY()) throw new AssertionError();
        }
        for (int i = 0; i < count; i++) {
            if (codes[i] != glyphs.getGlyphCode(i) || indices[i] != glyphs.getGlyphCharIndex(i))
                throw new AssertionError();
            System.out.println(glyphs.getGlyphCode(i) + "@" + glyphs.getGlyphCharIndex(i)
                    + " x10=" + Math.round(glyphs.getGlyphPosition(i).getX() * 10));
        }
        System.out.println("end10=" + Math.round(glyphs.getGlyphPosition(count).getX() * 10));
    }

    static void layout(Font font, FontRenderContext context, String text, int flags) {
        // Exclude the padding so clusters must be relative to the selected range.
        char[] input = (" " + text + " ").toCharArray();
        inspect(font, context, font.layoutGlyphVector(context, input, 1, input.length - 1, flags));
    }

    public static void main(String[] args) throws Exception {
        Font face;
        try (InputStream input = FontGlyphsProbe.class.getResourceAsStream("/DejaVuSans.ttf")) {
            face = Font.createFont(Font.TRUETYPE_FONT, input);
        }
        Font font = face.deriveFont(16f);
        System.out.println(face.getName() + " " + face.getSize() + " " + font.getSize()
                + " " + font.getSize2D() + " " + font.getStyle() + " " + font.getNumGlyphs());
        System.out.println(font.canDisplay(65) + " " + font.canDisplay(0x1f600)
                + " " + font.canDisplay(0x10ffff));
        FontRenderContext context = new FontRenderContext(null, true, true);
        strike(face.deriveFont(32f), context);
        inspect(font, context, font.createGlyphVector(context, "A\ud83d\ude00B"));
        layout(font, context, "AV office", Font.LAYOUT_LEFT_TO_RIGHT);
        layout(font, context, "A\ud83d\ude00B", Font.LAYOUT_LEFT_TO_RIGHT);
        layout(font, context, "A\ud83d\ude00B", Font.LAYOUT_RIGHT_TO_LEFT);
        layout(font, context, "مرحبا", Font.LAYOUT_RIGHT_TO_LEFT);
        layout(font, context, "x\u0301", Font.LAYOUT_LEFT_TO_RIGHT);
        layout(font, new FontRenderContext(null, true, false), "AV", Font.LAYOUT_LEFT_TO_RIGHT);
        layout(font, context, "", Font.LAYOUT_LEFT_TO_RIGHT);
        for (String extra : args) {
            layout(font, context, extra, Font.LAYOUT_LEFT_TO_RIGHT);
        }
    }
}
