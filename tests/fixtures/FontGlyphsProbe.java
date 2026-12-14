import java.awt.Font;
import java.awt.font.FontRenderContext;
import java.awt.font.GlyphVector;
import java.io.InputStream;

public class FontGlyphsProbe {
    static void inspect(Font font, FontRenderContext context, GlyphVector glyphs) {
        int count = glyphs.getNumGlyphs();
        System.out.println("glyphs " + count + " " + (glyphs.getFont() == font)
                + " " + (glyphs.getFontRenderContext() == context));
        for (int i = 0; i < count; i++) {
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
