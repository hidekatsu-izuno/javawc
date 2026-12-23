import java.awt.Font;
import java.awt.RenderingHints;
import java.awt.font.FontRenderContext;
import java.awt.font.LayoutPath;
import java.awt.geom.Point2D;
import java.awt.geom.AffineTransform;
import java.awt.font.TextLayout;
import java.awt.font.TextAttribute;
import java.awt.font.LineMetrics;
import java.text.StringCharacterIterator;
import java.awt.font.TextHitInfo;

public class FontLayoutProbe {
    // Two straight baselines separated by a jump at advance 10.
    private static class SplitPath extends LayoutPath {
        public boolean pointToPath(Point2D point, Point2D location) {
            double x = point.getX();
            boolean before = x <= 10;
            location.setLocation(x, point.getY() - (before ? 0 : 20));
            return before;
        }

        public void pathToPoint(Point2D location, boolean preceding, Point2D point) {
            double x = location.getX();
            boolean before = x < 10 || (x == 10 && preceding);
            point.setLocation(x, location.getY() + (before ? 0 : 20));
        }
    }

    private static void path(LayoutPath path) {
        Point2D point = new Point2D.Double(12, 23);
        Point2D location = new Point2D.Float();
        boolean preceding = path.pointToPath(point, location);
        System.out.println(preceding + ":" + location.getX() + ":" + location.getY());
        path.pathToPoint(location, preceding, point);
        System.out.println(point.getX() + ":" + point.getY());
        location.setLocation(10, 1);
        path.pathToPoint(location, true, point);
        System.out.println(point.getY());
        path.pathToPoint(location, false, point);
        System.out.println(point.getY());
    }

    static void coordinates(Point2D p) {
        System.out.print(Math.round(p.getX() * 100) + "," + Math.round(p.getY() * 100) + " ");
    }

    static void baseline(TextLayout line) {
        LayoutPath path = line.getLayoutPath();
        if (path == null || path != line.getLayoutPath()) throw new AssertionError();
        System.out.println(Math.round(line.getAdvance() * 100) + " " + Math.round(line.getAscent() * 100));
        Point2D p = new Point2D.Double();
        for (double distance : new double[]{-7, 0, 5, 19, 40, 81}) {
            p.setLocation(distance, 2);
            path.pathToPoint(p, false, p);
            coordinates(p);
            System.out.print(path.pointToPath(p, p) + " ");
            coordinates(p);
            System.out.println();
        }
        for (int i = 0; i <= line.getCharacterCount(); i++) {
            line.hitToPoint(TextHitInfo.leading(i), p);
            coordinates(p);
            line.hitToPoint(TextHitInfo.trailing(i - 1), p);
            coordinates(p);
            System.out.println();
        }
    }

    static void bounds(java.awt.Shape shape) {
        java.awt.geom.Rectangle2D r = shape.getBounds2D();
        System.out.println(Math.round(r.getX() * 100) + "," + Math.round(r.getY() * 100)
                + "," + Math.round(r.getWidth() * 100) + "," + Math.round(r.getHeight() * 100));
    }

    static void pathSamples(String label, TextLayout line) {
        LayoutPath path = line.getLayoutPath();
        System.out.println(label + " " + (path != null) + " " + Math.round(line.getAdvance() * 64));
        if (path == null) return;
        for (double x : new double[]{-2, 0, 3, 13, 25, 35, line.getAdvance(), line.getAdvance() + 3}) {
            for (boolean before : new boolean[]{true, false}) {
                Point2D p = new Point2D.Double(x, 2);
                path.pathToPoint(p, before, p);
                coordinates(p);
                System.out.print(path.pointToPath(p, p) + " ");
                coordinates(p);
                System.out.println();
            }
        }
    }

    static void folds(Font font, FontRenderContext context) {
        float step = new TextLayout("A", font, context).getAdvance();
        for (double[] axis : new double[][]{{1, 0}, {0, 1}, {.6, .8}, {-.8, .6}}) {
            double a = axis[0], b = axis[1];
            Font forward = font.deriveFont(new AffineTransform(a, b, -b, a, 0, 0));
            for (double gap : new double[]{0, 5}) {
                Font back = font.deriveFont(new AffineTransform(-a, -b, b, -a, -gap*b, gap*a));
                java.text.AttributedString runs = new java.text.AttributedString("AAAA");
                runs.addAttribute(TextAttribute.FONT, forward, 0, 2);
                runs.addAttribute(TextAttribute.FONT, back, 2, 4);
                TextLayout line = new TextLayout(runs.getIterator(), context);
                LayoutPath path = line.getLayoutPath();
                for (double s : new double[]{-3, 0, 4, step, 2*step, 2*step+4}) {
                    for (double t : new double[]{-4, 0, 2.5, 5, 8}) {
                        Point2D p = new Point2D.Double(s*a-t*b, s*b+t*a);
                        TextHitInfo hit = line.hitTestChar((float)p.getX(), (float)p.getY());
                        boolean before = path.pointToPath(p, p);
                        System.out.print("fold " + a + " " + gap + " " + s + " " + t + " "
                                + hit.getInsertionIndex() + " " + before + " ");
                        coordinates(p);
                        path.pathToPoint(p, before, p);
                        coordinates(p);
                        System.out.println();
                    }
                }
            }
        }
    }

    static void paths(Font font, FontRenderContext context) {
        folds(font, context);
        Font turned = font.deriveFont(AffineTransform.getQuadrantRotateInstance(1));
        Font moved = font.deriveFont(AffineTransform.getTranslateInstance(3, 8));
        pathSamples("empty turn", new TextLayout("\u200b", turned, context));
        pathSamples("empty translation", new TextLayout("\u200b", moved, context));
        pathSamples("bidi translation", new TextLayout("AאבB", moved, context));
        for (String text : new String[]{"\u200bA", "A\u200b", "A\u200bB", "\u200b\u200b"}) {
            java.text.AttributedString runs = new java.text.AttributedString(text);
            runs.addAttribute(TextAttribute.FONT, font);
            int i = text.indexOf('\u200b');
            runs.addAttribute(TextAttribute.FONT, turned, i, i + 1);
            pathSamples("empty run " + i, new TextLayout(runs.getIterator(), context));
        }
        for (AffineTransform tx : new AffineTransform[]{
                AffineTransform.getQuadrantRotateInstance(1),
                AffineTransform.getQuadrantRotateInstance(2),
                AffineTransform.getTranslateInstance(8, -4),
                new AffineTransform(0.6, 0.8, -0.8, 0.6, 3, 7)}) {
            TextLayout line = new TextLayout("Abcd", font.deriveFont(tx), context);
            baseline(line);
            bounds(line.getCaretShape(TextHitInfo.leading(1)));
            bounds(line.getLogicalHighlightShape(1, 3));
            bounds(line.getVisualHighlightShape(TextHitInfo.leading(0), TextHitInfo.trailing(3)));
            Point2D p = new Point2D.Double();
            for (int i = -4; i < 61; i += 5) {
                p.setLocation(i, 1);
                line.getLayoutPath().pathToPoint(p, false, p);
                TextHitInfo hit = line.hitTestChar((float)p.getX(), (float)p.getY());
                System.out.println(hit.getCharIndex() + " " + hit.isLeadingEdge());
            }
        }
        java.text.AttributedString mixed = new java.text.AttributedString("Abcd");
        mixed.addAttribute(java.awt.font.TextAttribute.FONT, font, 0, 2);
        mixed.addAttribute(java.awt.font.TextAttribute.FONT,
                font.deriveFont(AffineTransform.getQuadrantRotateInstance(1)), 2, 4);
        TextLayout corner = new TextLayout(mixed.getIterator(), context);
        baseline(corner);
        // Ink on both sides of the bend, with no ink in the unused quadrant.
        java.awt.image.BufferedImage image = new java.awt.image.BufferedImage(64, 64,
                java.awt.image.BufferedImage.TYPE_INT_ARGB);
        java.awt.Graphics2D pen = image.createGraphics();
        corner.draw(pen, 8, 28);
        pen.dispose();
        int quadrants = 0;
        for (int y = 0; y < 64; y++) {
            for (int x = 0; x < 64; x++) {
                if (image.getRGB(x, y) != 0)
                    quadrants |= 1 << ((x >= 30 ? 1 : 0) + (y >= 28 ? 2 : 0));
            }
        }
        System.out.println("corner ink " + quadrants);
        bounds(corner.getLogicalHighlightShape(0, 4));
        float joint = new TextLayout("Ab", font, context).getAdvance();
        for (boolean before : new boolean[]{true, false}) {
            Point2D p = new Point2D.Double(joint, -3);
            corner.getLayoutPath().pathToPoint(p, before, p);
            coordinates(p);
            System.out.println();
        }
    }

    static void pixel(java.awt.Rectangle r) {
        System.out.print(r.x + "," + r.y + "," + r.width + "," + r.height + " ");
    }

    static void lcdBounds(Font font) {
        Object[] hints = {
            RenderingHints.VALUE_TEXT_ANTIALIAS_LCD_HRGB,
            RenderingHints.VALUE_TEXT_ANTIALIAS_LCD_HBGR,
            RenderingHints.VALUE_TEXT_ANTIALIAS_LCD_VRGB,
            RenderingHints.VALUE_TEXT_ANTIALIAS_LCD_VBGR
        };
        FontRenderContext scaled = new FontRenderContext(
                AffineTransform.getScaleInstance(2, 2), false, false);
        for (int mode = 0; mode < hints.length; mode++) {
            for (boolean fractional : new boolean[]{true, false}) {
                FontRenderContext frc = new FontRenderContext(null, hints[mode],
                        fractional ? RenderingHints.VALUE_FRACTIONALMETRICS_ON
                                   : RenderingHints.VALUE_FRACTIONALMETRICS_OFF);
                for (String s : new String[]{"A", "B", "I", "C", "W", "i", "j", "y", " ",
                                             "ABC", "Test", "Wi", "j ", " A"}) {
                    java.awt.font.GlyphVector glyphs = font.createGlyphVector(frc, s);
                    TextLayout layout = new TextLayout(s, font, frc);
                    System.out.print("lcd " + mode + " " + fractional + " [" + s + "] ");
                    for (FontRenderContext device : new FontRenderContext[]{null, scaled}) {
                        pixel(glyphs.getPixelBounds(device, 0.25f, -1.5f));
                        pixel(glyphs.getGlyphPixelBounds(glyphs.getNumGlyphs() - 1, device, 0.25f, -1.5f));
                        pixel(layout.getPixelBounds(device, 0.25f, -1.5f));
                    }
                    System.out.println();
                }
            }
        }
    }

    static void pixels(Font font, FontRenderContext context) {
        for (AffineTransform tx : new AffineTransform[]{
                null, AffineTransform.getScaleInstance(2, 2),
                AffineTransform.getTranslateInstance(6, 11),
                AffineTransform.getQuadrantRotateInstance(1)}) {
            FontRenderContext device = tx == null ? null : new FontRenderContext(tx, true, true);
            for (String s : new String[]{"A", " ", "ABC", "iWi", "Test", "y "}) {
                java.awt.font.GlyphVector g = font.createGlyphVector(context, s);
                TextLayout t = new TextLayout(s, font, context);
                for (float x : new float[]{0, 0.25f, 0.5f, 0.75f, -2.5f, 7}) {
                    System.out.print(s + " " + x + " ");
                    pixel(g.getPixelBounds(device, x, x));
                    pixel(g.getGlyphPixelBounds(g.getNumGlyphs() - 1, device, x, x));
                    pixel(t.getPixelBounds(device, x, x));
                    System.out.println();
                }
            }
        }
        for (boolean aa : new boolean[]{false, true}) {
            FontRenderContext hinted = new FontRenderContext(null, aa, false);
            for (String s : new String[]{"A", "W", "y", " ", "ABC", "iWi", "Test"}) {
                System.out.print("hinted " + aa + " " + s + " ");
                pixel(font.createGlyphVector(hinted, s).getPixelBounds(null, 0, 0));
                pixel(new TextLayout(s, font, hinted).getPixelBounds(null, 0, 0));
                System.out.println();
            }
        }
        java.awt.font.GlyphVector edited = font.createGlyphVector(context, "Ax");
        edited.setGlyphPosition(1, new Point2D.Double(-11.25, 20.75));
        edited.setGlyphTransform(1, AffineTransform.getTranslateInstance(4, -3));
        pixel(edited.getPixelBounds(null, 0, 0));
        pixel(edited.getGlyphPixelBounds(1, null, 0, 0));
        System.out.println();
    }

    static void hits(TextLayout layout) {
        java.awt.geom.Rectangle2D bounds = new java.awt.geom.Rectangle2D.Double(7, -15, 17, 20);
        for (int y : new int[] {-19, -3, 5}) {
            for (int x = -2; x < 65; x += 2) {
                TextHitInfo normal = layout.hitTestChar(x, y);
                TextHitInfo clipped = layout.hitTestChar(x, y, bounds);
                System.out.print((normal.getCharIndex() * 2 + (normal.isLeadingEdge() ? 0 : 1))
                        + "/" + (clipped.getCharIndex() * 2 + (clipped.isLeadingEdge() ? 0 : 1)) + " ");
            }
            System.out.println();
        }
    }

    static void contour(java.awt.Shape shape) {
        java.awt.geom.PathIterator path = shape.getPathIterator(null);
        double[] xy = new double[6];
        int hash = 1;
        while (!path.isDone()) {
            int kind = path.currentSegment(xy);
            hash = hash * 31 + kind;
            if (kind != java.awt.geom.PathIterator.SEG_CLOSE) {
                hash = hash * 31 + (int)Math.round(xy[0] * 64);
                hash = hash * 31 + (int)Math.round(xy[1] * 64);
            }
            path.next();
        }
        System.out.print((shape instanceof java.awt.geom.GeneralPath) + "/" + path.getWindingRule() + "/" + hash + " ");
    }

    static void highlight(java.awt.Shape shape) {
        contour(shape);
        java.awt.geom.Rectangle2D bounds = shape.getBounds2D();
        System.out.print(Math.round(bounds.getX() * 32) + "," + Math.round(bounds.getWidth() * 32) + " ");
        for (int y : new int[] {-14, 3}) {
            int mask = 0;
            for (int x = -4; x < 80; x += 4) mask = mask * 2 + (shape.contains(x + 0.2, y) ? 1 : 0);
            System.out.print(mask + " ");
        }
    }

    static void selections(TextLayout line) {
        int n = line.getCharacterCount();
        java.awt.Rectangle bounds = new java.awt.Rectangle(-5, -17, 86, 23);
        for (int i = 0; i <= n; i++) {
            TextHitInfo a = TextHitInfo.leading(i);
            TextHitInfo b = TextHitInfo.trailing(n - i - 1);
            contour(line.getCaretShape(a, bounds));
            for (int v : line.getLogicalRangesForVisualSelection(a, b)) System.out.print(v + ",");
            System.out.print(" / ");
            highlight(line.getVisualHighlightShape(a, b, bounds));
            highlight(line.getLogicalHighlightShape(n - i, i, bounds));
            System.out.println();
        }
        try {
            line.getLogicalRangesForVisualSelection(null, TextHitInfo.leading(0));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            line.getVisualHighlightShape(TextHitInfo.leading(n + 1), TextHitInfo.leading(0));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
        try {
            line.getLogicalHighlightShape(0, n, null);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
    }

    static void hitTests(Font font, FontRenderContext context) {
        for (int cp : new int[]{0xad, 0x34f, 0x61c, 0x17b4, 0x180b, 0x200b, 0x200d, 0x202b,
                0x2060, 0x206a, 0xfe0f, 0xfeff, 0xfff0, 0x1d173, 0xe0001, 0xe0100, 0xe1000}) {
            String text = "A" + new String(Character.toChars(cp)) + "B";
            System.out.println("control " + cp + " " + font.canDisplay(cp) + " "
                    + font.canDisplayUpTo(text) + " "
                    + font.canDisplayUpTo(new StringCharacterIterator(text), 0, text.length()) + " "
                    + font.createGlyphVector(context, text).getGlyphCode(1));
        }
        for (String text : new String[]{"iWi", "a😀b", "a\u0301b", "abc אבג", "אב 123", "אבג", "A\tB"})
        {
            TextLayout sample = new TextLayout(text, font, context);
            hits(sample);
            selections(sample);
        }
        for (char control : new char[]{'\t','\n','\r','\u200b','\u200c','\u200d','\u200e','\u200f'}) {
            String s = "A" + control + "B";
            TextLayout line = new TextLayout(s, font, context);
            System.out.println(line.getNextRightHit(0).getInsertionIndex() + " "
                    + line.getNextLeftHit(2).getInsertionIndex());
            System.out.println(font.canDisplay(control) + " " + font.createGlyphVector(context, s).getGlyphCode(1)
                    + " " + font.layoutGlyphVector(context, s.toCharArray(), 0, 3, 0).getGlyphCode(1)
                    + " " + Math.round(font.getStringBounds(s, context).getWidth() * 64)
                    + " " + Math.round(line.getAdvance() * 64));
        }
        Font slanted = font.deriveFont(java.awt.geom.AffineTransform.getShearInstance(-0.4, 0));
        TextLayout tilted = new TextLayout("AXY", slanted, context);
        hits(tilted);
        selections(tilted);
        for (double shear : new double[] {-0.4, 0.4}) {
            TextLayout clipped = new TextLayout("AXY", font.deriveFont(
                    AffineTransform.getShearInstance(shear, 0)), context);
            for (int x : new int[] {0, 3, 8, 12, 17}) {
                java.awt.Rectangle r = new java.awt.Rectangle(x, -15, 9, 19);
                highlight(clipped.getLogicalHighlightShape(1, 2, r));
                highlight(clipped.getVisualHighlightShape(TextHitInfo.leading(2), TextHitInfo.leading(0), r));
                System.out.println();
            }
        }
        try {
            tilted.hitTestChar(3, 0, null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        java.text.AttributedString text = new java.text.AttributedString("AaBC");
        text.addAttribute(java.awt.font.TextAttribute.FONT, font.deriveFont(30f), 0, 1);
        text.addAttribute(java.awt.font.TextAttribute.FONT, slanted.deriveFont(10f), 1, 3);
        text.addAttribute(java.awt.font.TextAttribute.FONT, font, 3, 4);
        hits(new TextLayout(text.getIterator(), context));
    }

    static void boxes(String name, TextLayout layout) {
        int length = layout.getCharacterCount();
        if (!layout.getBlackBoxBounds(length, length).getPathIterator(null).isDone())
            throw new AssertionError("empty range");
        for (int invalid : new int[] {-1, length + 1}) {
            try {
                layout.getBlackBoxBounds(invalid, 0);
                throw new AssertionError("invalid range");
            } catch (IllegalArgumentException expected) {}
        }
        for (int i = 0; i <= length; i++) {
            // Also check reversed endpoints and logical order in the combined path.
            java.awt.Shape shape = i == length ? layout.getBlackBoxBounds(length, 0)
                    : layout.getBlackBoxBounds(i, i + 1);
            if (!(shape instanceof java.awt.geom.GeneralPath)) throw new AssertionError("path type");
            java.awt.geom.Rectangle2D box = shape.getBounds2D();
            java.awt.geom.PathIterator iter = shape.getPathIterator(null);
            double[] xy = new double[6];
            int starts = 0, order = 0;
            while (!iter.isDone()) {
                if (iter.currentSegment(xy) == java.awt.geom.PathIterator.SEG_MOVETO) {
                    starts++;
                    order = order * 31 + (int)Math.round(xy[0] * 64);
                }
                iter.next();
            }
            System.out.println("box " + name + " " + i + " " + starts + " " + order + " "
                    + Math.round(box.getX() * 64) + " " + Math.round(box.getY() * 64) + " "
                    + Math.round(box.getWidth() * 64) + " " + Math.round(box.getHeight() * 64));
        }
    }

    static void characterBounds(Font font, FontRenderContext context) {
        Font joined = font.deriveFont(java.util.Collections.singletonMap(
                java.awt.font.TextAttribute.LIGATURES, java.awt.font.TextAttribute.LIGATURES_ON));
        for (String text : new String[] {"fi", "ffi", "XffiY", "A\ud83d\ude00B", "e\u0301", "x\u0301B",
                "Z\u0301\u0323", "A\u200dB", "A\tB", "\u05d0\u05d1", "X\u05d0\u05d1Y",
                "\u0644\u0627", "\u05d0\u05b0\u05d1"}) {
            boxes(text, new TextLayout(text, joined, context));
        }
        java.text.AttributedString mixed = new java.text.AttributedString("AffiB");
        mixed.addAttribute(java.awt.font.TextAttribute.FONT, font);
        mixed.addAttribute(java.awt.font.TextAttribute.FONT, joined, 1, 4);
        boxes("styled", new TextLayout(mixed.getIterator(), context));
    }

    static void invalid(Runnable call) {
        try {
            call.run();
            throw new AssertionError("layout argument accepted");
        } catch (IllegalArgumentException e) {
            System.out.println("invalid " + e.getMessage());
        } catch (NullPointerException e) {
            System.out.println("null " + e.getMessage());
        }
    }

    static void caretPairs(Font font, FontRenderContext context) {
        java.awt.Rectangle bounds = new java.awt.Rectangle(-10, -20, 180, 35);
        int[] calls = {0};
        TextLayout.CaretPolicy before = new TextLayout.CaretPolicy() {
            public TextHitInfo getStrongCaret(TextHitInfo a, TextHitInfo b, TextLayout l) {
                calls[0]++;
                if (!a.isLeadingEdge() || b.isLeadingEdge()) throw new AssertionError();
                return TextHitInfo.trailing(b.getCharIndex());
            }
        };
        for (String text : new String[]{"AB", "AאבB", "אב12גד", "ab אב", "אב ab", "A😀B"}) {
            TextLayout line = new TextLayout(text, font, context);
            for (int i = 0; i <= line.getCharacterCount(); i++) {
                calls[0] = 0;
                System.out.print("carets " + text + " " + i);
                for (java.awt.Shape[] pair : new java.awt.Shape[][]{line.getCaretShapes(i),
                        line.getCaretShapes(i, bounds), line.getCaretShapes(i, bounds, before)}) {
                    for (java.awt.Shape shape : pair)
                        System.out.print(shape == null ? " -" : " " + Math.round(shape.getBounds2D().getX() * 100));
                }
                System.out.println(" calls=" + calls[0]);
            }
        }
        TextLayout line = new TextLayout("ab", font, context);
        TextHitInfo h = TextHitInfo.leading(1);
        invalid(() -> new TextLayout(null, (Font)null, context));
        invalid(() -> new TextLayout(null, font, context));
        invalid(() -> new TextLayout("", font, context));
        invalid(() -> new TextLayout("a", (java.util.Map<TextAttribute, Object>)null, context));
        invalid(() -> new TextLayout("", java.util.Collections.emptyMap(), context));
        invalid(() -> new TextLayout(null, context));
        invalid(() -> new TextLayout(new java.text.AttributedString("").getIterator(), context));
        invalid(() -> line.getCharacterLevel(3));
        invalid(() -> line.getCaretShapes(-1, null, null));
        invalid(() -> line.getCaretShapes(1, null, null));
        invalid(() -> line.getCaretShapes(1, bounds, null));
        invalid(() -> line.getCaretShape(h, null));
        invalid(() -> line.getCaretInfo(null));
        invalid(() -> line.getVisualOtherHit(TextHitInfo.trailing(2)));
        invalid(() -> line.getNextRightHit(-1, null));
        invalid(() -> line.getNextLeftHit(-1, null));
        invalid(() -> line.getNextLeftHit(3));
        invalid(() -> line.getNextRightHit(0, null));
        invalid(() -> line.getLogicalHighlightShape(-1, 0, null));
        invalid(() -> line.getLogicalHighlightShape(3, 0));
        invalid(() -> line.getVisualHighlightShape(h, h, null));
        invalid(() -> line.getBlackBoxBounds(3, 0));
        invalid(() -> line.hitToPoint(null, null));
        invalid(() -> line.hitToPoint(h, null));
        invalid(() -> line.draw(null, 0, 0));
    }

    public static void main(String[] args) throws Exception {
        path(new SplitPath());
        FontRenderContext shearContext = new FontRenderContext(null, true, true);
        Font italic = new Font("Dialog", Font.ITALIC, 20);
        System.out.println(Math.round(italic.getItalicAngle() * 1000));
        for (double shear : new double[] { -0.3, 0.25 }) {
            Font slanted = italic.deriveFont(java.awt.geom.AffineTransform.getShearInstance(shear, 0));
            TextLayout line = new TextLayout("Test", slanted, shearContext);
            System.out.println(Math.round(slanted.getItalicAngle() * 1000));
            System.out.println(Math.round(line.getAdvance() * 100));
            System.out.println(Math.round(line.getVisibleAdvance() * 100));
            for (TextHitInfo hit : new TextHitInfo[] { TextHitInfo.leading(1), TextHitInfo.trailing(-1),
                    TextHitInfo.leading(4), TextHitInfo.trailing(2) }) {
                for (float value : line.getCaretInfo(hit)) System.out.println(Math.round(value * 100));
                for (float value : line.getCaretInfo(hit, new java.awt.Rectangle(0, -30, 100, 50)))
                    System.out.println(Math.round(value * 100));
                System.out.println(Math.round(line.getCaretShape(hit).getBounds2D().getWidth() * 100));
            }
        }
        Font font = Font.createFont(Font.TRUETYPE_FONT,
                FontLayoutProbe.class.getResourceAsStream("/DejaVuSans.ttf")).deriveFont(16f);
        FontRenderContext context = new FontRenderContext(null, true, true);
        caretPairs(font, context);
        characterBounds(font, context);
        pixels(font, context);
        lcdBounds(font);
        paths(font, context);
        hitTests(font, context);
        String sample = "a😀b";
        System.out.println(font.hasUniformLineMetrics());
        LineMetrics line = font.getLineMetrics(sample, context);
        System.out.println(line.getNumChars() + ":" + line.getBaselineIndex());
        System.out.println(line.getHeight() + ":" + line.getAscent() + ":"
                + line.getDescent() + ":" + line.getLeading());
        System.out.println(line.getUnderlineOffset() + ":" + line.getUnderlineThickness()
                + ":" + line.getStrikethroughOffset() + ":" + line.getStrikethroughThickness());
        line.getBaselineOffsets()[0] = 9f;
        for (float offset : line.getBaselineOffsets()) System.out.println(offset);
        System.out.println(font.getLineMetrics(sample, 1, 3, context).getNumChars());
        System.out.println(font.getLineMetrics(sample.toCharArray(), 2, 1, context).getNumChars());
        System.out.println(font.getLineMetrics(new StringCharacterIterator(sample), 0, 3, context).getNumChars());
        for (String text : new String[]{"Hello", "abc אבג", "مرحبا", "אב 123", "a😀b"}) {
            TextLayout layout = new TextLayout(text, font, context);
            System.out.println(layout.getLayoutPath() == null);
            System.out.println(layout.getCharacterCount() + ":" + layout.isLeftToRight()
                    + ":" + layout.isVertical() + ":" + Math.round(layout.getAdvance() * 10));
            System.out.println(layout.getAscent() + ":" + layout.getDescent() + ":" + layout.getLeading());
            TextLayout.CaretPolicy second = new TextLayout.CaretPolicy() {
                public TextHitInfo getStrongCaret(TextHitInfo a, TextHitInfo b, TextLayout line) {
                    return b;
                }
            };
            for (int i = 0; i <= layout.getCharacterCount(); i++) {
                TextHitInfo h = TextHitInfo.afterOffset(i);
                System.out.println(text + " " + i + " " + layout.getNextLeftHit(h) + " "
                        + layout.getNextRightHit(h) + " " + layout.getVisualOtherHit(h));
                System.out.println(layout.getNextLeftHit(i) + " " + layout.getNextRightHit(i));
                System.out.println(layout.getNextLeftHit(i, second) + " " + layout.getNextRightHit(i, second));
            }
            for (int i = -1; i <= layout.getCharacterCount(); i++) {
                System.out.println(layout.getCharacterLevel(i));
            }
        }
        for (TextHitInfo h : new TextHitInfo[] {TextHitInfo.leading(3), TextHitInfo.trailing(1),
                TextHitInfo.beforeOffset(0), TextHitInfo.afterOffset(8)}) {
            System.out.println(h + ":" + h.getCharIndex() + ":" + h.getInsertionIndex()
                    + ":" + h.hashCode() + ":" + h.isLeadingEdge());
            System.out.println(h.getOtherHit() + ":" + h.getOffsetHit(-2));
            System.out.println(h.equals(h.getOtherHit().getOtherHit()) + ":" + h.equals((Object)h)
                    + ":" + h.equals(null) + ":" + h.equals("not a hit"));
        }
        try {
            new TextLayout("", font, context);
        } catch (IllegalArgumentException expected) {
            System.out.println("empty");
        }
    }
}
