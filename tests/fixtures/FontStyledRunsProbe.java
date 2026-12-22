import java.awt.*;
import java.awt.font.*;
import java.awt.image.BufferedImage;
import java.text.AttributedString;

public class FontStyledRunsProbe {
    static void close(float actual, float expected) {
        if (!(Math.abs(actual - expected) <= 0.02f)) throw new AssertionError(actual + " != " + expected);
    }
    static void checkTransforms(Font base, FontRenderContext context) {
        Font narrow = base.deriveFont(java.util.Collections.singletonMap(
                TextAttribute.WIDTH, TextAttribute.WIDTH_CONDENSED));
        Font high = base.deriveFont(java.util.Collections.singletonMap(
                TextAttribute.SUPERSCRIPT, TextAttribute.SUPERSCRIPT_SUPER));
        AttributedString text = new AttributedString("ABCD");
        text.addAttribute(TextAttribute.FONT, narrow, 0, 2);
        text.addAttribute(TextAttribute.FONT, high, 2, 4);
        TextLayout left = new TextLayout("AB", narrow, context);
        TextLayout right = new TextLayout("CD", high, context);
        TextLayout mixed = new TextLayout(text.getIterator(), context);
        close(mixed.getAdvance(), left.getAdvance() + right.getAdvance());
        close(mixed.getAscent(), Math.max(left.getAscent(), right.getAscent()));
        close(mixed.getDescent(), Math.max(left.getDescent(), right.getDescent()));
        close(mixed.getCaretInfo(TextHitInfo.leading(2))[0], left.getAdvance());
        close((float)mixed.getBlackBoxBounds(2, 4).getBounds2D().getY(),
                (float)right.getBlackBoxBounds(0, 2).getBounds2D().getY());
        System.out.println("transformed " + Math.round(mixed.getAdvance() * 100));
    }

    static void checkSlants(Font big, Font small, FontRenderContext context) {
        Font right = big.deriveFont(java.awt.geom.AffineTransform.getShearInstance(-0.25, 0));
        Font left = small.deriveFont(java.awt.geom.AffineTransform.getShearInstance(0.20, 0));
        for (Font[] fonts : new Font[][] {{right, small, left}, {big, left, right}, {left, right, big}}) {
            AttributedString text = new AttributedString("ABCDXY");
            for (int i = 0; i < fonts.length; i++)
                text.addAttribute(TextAttribute.FONT, fonts[i], i * 2, i * 2 + 2);
            TextLayout layout = new TextLayout(text.getIterator(), context);
            System.out.println("slant " + Math.round(layout.getAdvance() * 64));
            for (int i = 2; i <= 4; i += 2) {
                float[] before = layout.getCaretInfo(TextHitInfo.trailing(i - 1));
                float[] after = layout.getCaretInfo(TextHitInfo.leading(i));
                close(before[0], after[0]);
                System.out.println(Math.round(after[0] * 64) + " " + Math.round(after[1] * 64)
                        + " " + Math.round(before[2] * 64) + " " + Math.round(after[2] * 64));
                double x = layout.getBlackBoxBounds(i, i + 2).getBounds2D().getX();
                double isolated = new TextLayout(i == 2 ? "CD" : "XY", fonts[i / 2], context)
                        .getBlackBoxBounds(0, 2).getBounds2D().getX();
                close((float)(x - isolated), after[2] + fonts[i / 2].getItalicAngle() * after[3]);
            }
        }
    }

    static void checkSwap(Font big, Font small) {
        BufferedImage image = new BufferedImage(128, 100, BufferedImage.TYPE_INT_ARGB);
        Graphics2D pen = image.createGraphics();
        FontRenderContext frc = pen.getFontRenderContext();
        for (int mask = 0; mask < 4; mask++) {
            java.util.Map<TextAttribute,Object> attrs = new java.util.HashMap<>();
            attrs.put(TextAttribute.SWAP_COLORS, TextAttribute.SWAP_COLORS_ON);
            if ((mask & 1) != 0) attrs.put(TextAttribute.FOREGROUND, Color.MAGENTA);
            if ((mask & 2) != 0) attrs.put(TextAttribute.BACKGROUND, Color.CYAN);
            TextLayout layout = new TextLayout(" H ", big.deriveFont(attrs), frc);
            close((float)layout.getBounds().getWidth(), layout.getAdvance());
            close((float)layout.getBounds().getHeight(), layout.getAscent() + layout.getDescent());
            for (Color paint : new Color[]{Color.BLACK, Color.YELLOW, Color.GREEN, Color.WHITE}) {
                pen.setColor(paint);
                layout.draw(pen, 0, 34);
                System.out.println("swap " + mask + " " + image.getRGB(4, 25) + " " + image.getRGB(14, 25));
                if (!pen.getColor().equals(paint)) throw new AssertionError();
            }
        }
        AttributedString text = new AttributedString("          ");
        text.addAttribute(TextAttribute.FONT, small, 0, 5);
        text.addAttribute(TextAttribute.FONT, big, 5, 10);
        text.addAttribute(TextAttribute.FOREGROUND, Color.RED, 0, 5);
        text.addAttribute(TextAttribute.SWAP_COLORS, Boolean.TRUE, 0, 8);
        text.addAttribute(TextAttribute.SWAP_COLORS, Boolean.FALSE, 8, 10);
        text.addAttribute(TextAttribute.BACKGROUND, Color.BLUE, 8, 10);
        pen.setColor(Color.GREEN);
        new TextLayout(text.getIterator(), frc).draw(pen, 5, 84);
        System.out.println("bands " + image.getRGB(9, 80) + " " + image.getRGB(9, 62)
                + " " + image.getRGB(30, 62) + " " + image.getRGB(60, 62));
        pen.dispose();
    }

    static void checkDecorations(Font big) {
        FontRenderContext context = new FontRenderContext(null, false, false);
        for (int id = -1; id <= 5; id++) {
            java.util.Map<TextAttribute,Object> options = new java.util.HashMap<>();
            if (id < 0) options.put(TextAttribute.STRIKETHROUGH, TextAttribute.STRIKETHROUGH_ON);
            else options.put(TextAttribute.UNDERLINE, Integer.valueOf(id));
            Font decorated = big.deriveFont(options);
            TextLayout layout = new TextLayout("    ", decorated, context);
            java.awt.geom.Rectangle2D outline = layout.getOutline(null).getBounds2D();
            System.out.println("line " + id + " " + Math.round(outline.getY() * 64) + " "
                    + Math.round(outline.getWidth() * 64) + " " + Math.round(outline.getHeight() * 64)
                    + " " + Math.round(layout.getBounds().getWidth() * 64)
                    + " " + Math.round(layout.getBounds().getHeight() * 64));
            close((float)layout.getBlackBoxBounds(0, 4).getBounds2D().getWidth(), 0);
            BufferedImage image = new BufferedImage(56, 48, BufferedImage.TYPE_INT_ARGB);
            Graphics2D pen = image.createGraphics();
            pen.setColor(Color.BLUE);
            layout.draw(pen, 4, 30);
            pen.dispose();
            int count = 0, rows = 0, first = -1;
            for (int y = 0; y < 48; y++) {
                int before = count;
                for (int x = 0; x < 56; x++) {
                    if (image.getRGB(x, y) == Color.BLUE.getRGB()) count++;
                }
                if (before != count) {
                    if (first < 0) first = y;
                    rows++;
                }
            }
            System.out.println(first + " " + rows + " " + count);
        }
        AttributedString text = new AttributedString("        ");
        text.addAttribute(TextAttribute.FONT, big);
        text.addAttribute(TextAttribute.UNDERLINE, TextAttribute.UNDERLINE_ON, 1, 3);
        text.addAttribute(TextAttribute.FOREGROUND, Color.RED, 1, 3);
        text.addAttribute(TextAttribute.STRIKETHROUGH, TextAttribute.STRIKETHROUGH_ON, 4, 6);
        text.addAttribute(TextAttribute.FOREGROUND, Color.BLUE, 4, 6);
        text.addAttribute(TextAttribute.INPUT_METHOD_UNDERLINE, TextAttribute.UNDERLINE_LOW_DOTTED, 6, 8);
        BufferedImage image = new BufferedImage(90, 48, BufferedImage.TYPE_INT_ARGB);
        Graphics2D pen = image.createGraphics();
        pen.setColor(Color.GREEN);
        new TextLayout(text.getIterator(), context).draw(pen, 0, 32);
        System.out.println(image.getRGB(15, 32) == Color.RED.getRGB()
                && image.getRGB(35, 32) == 0 && image.getRGB(45, 23) == Color.BLUE.getRGB()
                && image.getRGB(64, 33) == Color.GREEN.getRGB() && image.getRGB(65, 33) == 0
                && pen.getColor().equals(Color.GREEN));
        pen.dispose();
    }

    static void checkTracking(Font big, FontRenderContext context, float value) {
        java.util.Map<TextAttribute,Object> options = new java.util.HashMap<>();
        options.put(TextAttribute.TRACKING, value);
        options.put(TextAttribute.LIGATURES, TextAttribute.LIGATURES_ON);
        Font tracked = big.deriveFont(options);
        float gap = value * big.getSize2D();
        TextLayout plain = new TextLayout("AV ", big, context);
        TextLayout spaced = new TextLayout("AV ", tracked, context);
        close(spaced.getAdvance(), plain.getAdvance() + gap * 3);
        close(spaced.getVisibleAdvance(), plain.getVisibleAdvance() + gap * 2);
        close(spaced.getCaretInfo(TextHitInfo.leading(1))[0],
                plain.getCaretInfo(TextHitInfo.leading(1))[0] + gap);
        close((float)tracked.getStringBounds("AV ", context).getWidth(), spaced.getAdvance());
        GlyphVector separate = tracked.createGlyphVector(context, "ffi");
        GlyphVector joined = tracked.layoutGlyphVector(context, "ffi".toCharArray(), 0, 3, 0);
        close((float)separate.getGlyphPosition(3).getX(),
                (float)big.createGlyphVector(context, "ffi").getGlyphPosition(3).getX() + gap * 3);
        float combined = new TextLayout("ffi", tracked, context).getAdvance();
        close((float)joined.getGlyphPosition(1).getX(), combined);
        options.remove(TextAttribute.TRACKING);
        close(combined, new TextLayout("ffi", big.deriveFont(options), context).getAdvance() + gap);
        AttributedString runs = new AttributedString("ffiAV ");
        runs.addAttribute(TextAttribute.FONT, tracked, 0, 3);
        runs.addAttribute(TextAttribute.FONT, big, 3, 6);
        close(new TextLayout(runs.getIterator(), context).getAdvance(), combined + plain.getAdvance());
        close(new TextMeasurer(runs.getIterator(), context).getAdvanceBetween(0, 3), combined);
        BufferedImage image = new BufferedImage(160, 96, BufferedImage.TYPE_INT_ARGB);
        Graphics2D pen = image.createGraphics();
        pen.setFont(tracked);
        pen.drawString("", 0, 0);
        pen.drawString("AVffi", 5, 36);
        new TextLayout("AVffi", tracked, pen.getFontRenderContext()).draw(pen, 5, 84);
        pen.dispose();
        int ink = 0;
        for (int y = 0; y < 48; y++) for (int x = 0; x < 160; x++) {
            int pixel = image.getRGB(x, y);
            if (pixel != image.getRGB(x, y + 48)) throw new AssertionError("drawString");
            if (pixel != 0) ink++;
        }
        if (ink == 0) throw new AssertionError();
        System.out.println(Math.round(spaced.getAdvance() * 64) + " " + Math.round(combined * 64));
    }

    public static void main(String[] args) throws Exception {
        Font small = Font.createFont(Font.TRUETYPE_FONT,
                FontStyledRunsProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(12f);
        Font big = small.deriveFont(32f);
        FontRenderContext frc = new FontRenderContext(null, true, true);
        java.util.Map<TextAttribute,Object> options = new java.util.HashMap<>();
        options.put(TextAttribute.KERNING, TextAttribute.KERNING_ON);
        checkTransforms(big, frc);
        checkSlants(big, small, frc);
        checkTransforms(big, new FontRenderContext(null, true, false));
        checkSwap(big, small);
        checkDecorations(big);
        checkTracking(big, frc, .1f);
        checkTracking(big, new FontRenderContext(null, true, false), -.05f);
        for (float value : new float[]{-2f, -1f, 10f, 11f, Float.NaN}) {
            java.util.Map<TextAttribute,Object> tracking = new java.util.HashMap<>();
            tracking.put(TextAttribute.TRACKING, value);
            float gap = value >= -1 && value <= 10 ? value * 32 : 0;
            close(new TextLayout("A", big.deriveFont(tracking), frc).getAdvance(),
                    new TextLayout("A", big, frc).getAdvance() + gap);
        }
        Font kerned = big.deriveFont(options);
        options.clear();
        options.put(TextAttribute.LIGATURES, TextAttribute.LIGATURES_ON);
        Font joined = big.deriveFont(options);
        float av = new TextLayout("AV", kerned, frc).getAdvance();
        float ffi = new TextLayout("ffi", joined, frc).getAdvance();
        close(av, (float)kerned.getStringBounds("AV", frc).getWidth());
        close(ffi, (float)joined.getStringBounds("ffi", frc).getWidth());
        System.out.println(Math.round(av * 64) + " " + Math.round(ffi * 64));
        System.out.println(joined.layoutGlyphVector(frc, "office".toCharArray(), 0, 6, 0).getNumGlyphs()
                + " " + joined.createGlyphVector(frc, "office").getNumGlyphs());
        close(av, (float)kerned.layoutGlyphVector(frc, "AV".toCharArray(), 0, 2, 0).getGlyphPosition(2).getX());
        AttributedString shaped = new AttributedString("AVffiAV");
        shaped.addAttribute(TextAttribute.FONT, kerned, 0, 2);
        shaped.addAttribute(TextAttribute.FONT, joined, 2, 5);
        shaped.addAttribute(TextAttribute.FONT, big, 5, 7);
        shaped.addAttribute(TextAttribute.KERNING, TextAttribute.KERNING_ON, 5, 7);
        float plain = new TextLayout("AV", big, frc).getAdvance();
        close(new TextLayout(shaped.getIterator(), frc).getAdvance(), av + ffi + plain);
        close(new TextMeasurer(shaped.getIterator(), frc).getAdvanceBetween(2, 5), ffi);
        AttributedString text = new AttributedString("!AA BB!");
        text.addAttribute(TextAttribute.FONT, small);
        text.addAttribute(TextAttribute.FONT, big, 4, 6);
        text.addAttribute(TextAttribute.FOREGROUND, Color.RED, 1, 3);
        text.addAttribute(TextAttribute.FOREGROUND, Color.BLUE, 4, 6);
        TextLayout mixed = new TextLayout(text.getIterator(null, 1, 6), frc);
        TextLayout copy = new TextLayout(text.getIterator(null, 1, 6), frc);
        System.out.println(mixed.equals((Object)copy) + " " + mixed.equals(copy) + " " + mixed.equals(mixed));
        System.out.println(mixed.equals((Object)"AA BB"));
        TextLayout a = new TextLayout("AA ", small, frc);
        TextLayout b = new TextLayout("BB", big, frc);
        close(mixed.getAdvance(), a.getAdvance() + b.getAdvance());
        close(mixed.getAscent(), b.getAscent());
        close(mixed.getCaretInfo(TextHitInfo.leading(3))[0], a.getAdvance());
        TextMeasurer m = new TextMeasurer(text.getIterator(null, 1, 6), frc);
        close(m.getAdvanceBetween(4, 6), b.getAdvance());
        close(m.getLayout(1, 6).getAdvance(), mixed.getAdvance());
        LineBreakMeasurer lines = new LineBreakMeasurer(text.getIterator(null, 1, 6), frc);
        close(lines.nextLayout(a.getAdvance() + 1).getAdvance(), a.getAdvance());
        close(lines.nextLayout(200).getAdvance(), b.getAdvance());
        BufferedImage image = new BufferedImage(130, 48, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = image.createGraphics();
        g.setColor(Color.GREEN);
        mixed.draw(g, 1, 36);
        boolean red = false, blue = false;
        for (int y = 0; y < 48; y++) for (int x = 0; x < 130; x++) {
            int rgb = image.getRGB(x, y);
            red |= x < a.getAdvance() && (rgb & 0xffffff) == 0xff0000;
            blue |= x > a.getAdvance() && (rgb & 0xffffff) == 0xff;
        }
        System.out.println(red + " " + blue + " " + g.getColor().equals(Color.GREEN));
        System.out.println(mixed.getBounds().getHeight() > a.getBounds().getHeight());
        AttributedString spaces = new AttributedString("!        !");
        spaces.addAttribute(TextAttribute.FONT, big);
        spaces.addAttribute(TextAttribute.BACKGROUND, Color.YELLOW, 1, 4);
        spaces.addAttribute(TextAttribute.BACKGROUND, Color.CYAN, 6, 9);
        BufferedImage bands = new BufferedImage(110, 80, BufferedImage.TYPE_INT_ARGB);
        Graphics2D bg = bands.createGraphics();
        bg.setColor(Color.RED);
        new TextLayout(spaces.getIterator(null, 1, 9), frc).draw(bg, 7, 33);
        new TextLayout(spaces.getIterator(null, 1, 4), frc).draw(bg, 7, 70);
        System.out.println(bands.getRGB(12, 28) == Color.YELLOW.getRGB()
                && bands.getRGB(48, 28) == 0 && bands.getRGB(80, 28) == Color.CYAN.getRGB()
                && bands.getRGB(12, 65) == Color.YELLOW.getRGB() && bands.getRGB(3, 65) == 0);
        System.out.println(bg.getColor().equals(Color.RED) && bg.getTransform().isIdentity());
        bg.dispose();
        g.dispose();
    }
}
