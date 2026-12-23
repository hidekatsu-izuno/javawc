package demo;

import java.awt.*;
import java.awt.color.ColorSpace;
import java.awt.font.NumericShaper;
import java.awt.font.TextAttribute;
import java.awt.font.TransformAttribute;
import java.awt.geom.AffineTransform;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.util.HashMap;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import javax.accessibility.AccessibleComponent;

public class BrowserStyles {
    private final Label status = new Label("Waiting");
    private final Label sample = new Label("JavaWC");
    private final AccessibleComponent style = sample.getAccessibleContext().getAccessibleComponent();
    private final Font font = new Font("Monospaced", Font.BOLD, 20);
    private boolean measured;
    private int features;
    private int underline;
    private int colorMode;
    private int shadeMode;

    public static void main(String[] args) throws Exception {
        checkStyleStream();
        new BrowserStyles().open();
    }

    private static final class Metrics extends FontMetrics {
        private static final long serialVersionUID = 1L;
        Metrics(Font font) { super(font); }
        public int getAscent() { return font.getSize() + 1; }
    }

    private static void checkStyleStream() throws Exception {
        AffineTransform matrix = AffineTransform.getTranslateInstance(3, -2);
        Font base = new Font("Monospaced", Font.PLAIN, 14);
        Font reset = base.deriveFont(matrix).deriveFont(new AffineTransform());
        if (!reset.equals(base) || reset.hashCode() != base.hashCode() || reset.isTransformed()
                || reset.getAttributes().get(TextAttribute.TRANSFORM) != null)
            throw new AssertionError("font transform reset");
        Font scaled = base.deriveFont(AffineTransform.getScaleInstance(2, 1));
        Font cancelled = scaled.deriveFont(java.util.Collections.singletonMap(TextAttribute.WIDTH, 0.5f));
        if (!cancelled.getTransform().isIdentity() || !cancelled.isTransformed())
            throw new AssertionError("font width and transform");
        HashMap<TextAttribute, Object> attributes = new HashMap<>();
        attributes.put(TextAttribute.TRACKING, 0.125f);
        attributes.put(TextAttribute.WEIGHT, TextAttribute.WEIGHT_SEMIBOLD);
        attributes.put(TextAttribute.POSTURE, -0.125f);
        Font source = new Font("Monospaced", Font.BOLD, 14).deriveFont(14.5f).deriveFont(matrix).deriveFont(attributes);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(new TransformAttribute(matrix));
            out.writeObject(new TransformAttribute(null));
            out.writeObject(TextAttribute.TRANSFORM);
            out.writeObject(new Color(0.123f, 0.456f, 0.789f, 0.222f));
            out.writeObject(SystemColor.window);
            out.writeObject(SystemColor.activeCaptionText);
            out.writeObject(new Color(ColorSpace.getInstance(ColorSpace.CS_GRAY), new float[]{0.25f}, 0.75f));
            out.writeObject(NumericShaper.getShaper(NumericShaper.Range.NKO));
            out.writeObject(NumericShaper.getContextualShaper(NumericShaper.THAI, NumericShaper.THAI));
            out.writeObject(source);
            out.writeObject(new Metrics(source));
        }
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            AffineTransform restored = ((TransformAttribute) in.readObject()).getTransform();
            if (!restored.equals(matrix) || restored.getType() != AffineTransform.TYPE_TRANSLATION
                    || in.readObject() != TransformAttribute.IDENTITY || in.readObject() != TextAttribute.TRANSFORM)
                throw new AssertionError("transform stream");
            float[] rgba = ((Color) in.readObject()).getRGBComponents(null);
            if (rgba[0] != 0.123f || rgba[3] != 0.222f || in.readObject() != SystemColor.window
                    || in.readObject() != SystemColor.activeCaptionText)
                throw new AssertionError("color stream");
            Color gray = (Color) in.readObject();
            if (gray.getColorSpace().getType() != ColorSpace.TYPE_GRAY || gray.getComponents(null)[0] != 0.25f)
                throw new AssertionError("gray stream");
            NumericShaper fixed = (NumericShaper) in.readObject();
            NumericShaper contextual = (NumericShaper) in.readObject();
            char[] digits = "12 A3".toCharArray();
            fixed.shape(digits, 0, 1);
            contextual.shape(digits, 1, 4);
            if (!new String(digits).equals("\u07c1\u0e52 A3") || !fixed.getRangeSet().isEmpty())
                throw new AssertionError("numeric shaping stream");
            Font restoredFont = (Font) in.readObject();
            Metrics metrics = (Metrics) in.readObject();
            if (metrics.getFont() != restoredFont || metrics.getAscent() != source.getSize() + 1)
                throw new AssertionError("metrics stream");
            java.awt.font.FontRenderContext context = new java.awt.font.FontRenderContext(null, true, true);
            if (!source.equals(restoredFont) || restoredFont.getStyle() != Font.PLAIN
                    || !TextAttribute.WEIGHT_SEMIBOLD.equals(restoredFont.getAttributes().get(TextAttribute.WEIGHT))
                    || !Float.valueOf(-0.125f).equals(restoredFont.getAttributes().get(TextAttribute.POSTURE))
                    || !source.getStringBounds("ABC", context)
                    .equals(restoredFont.getStringBounds("ABC", context)))
                throw new AssertionError("font stream");
        }
    }

    private static BufferedImage icon(int side, Color color) {
        BufferedImage image = new BufferedImage(side, side, BufferedImage.TYPE_INT_ARGB);
        Graphics g = image.getGraphics();
        g.setColor(color);
        g.fillRect(0, 0, side, side);
        g.dispose();
        return image;
    }

    private static Image icons(Frame frame) {
        if (frame.getIconImage() != null || !frame.getIconImages().isEmpty())
            throw new AssertionError("initial icons");
        int[] changes = {0};
        frame.addPropertyChangeListener("iconImage", e -> {
            if (e.getOldValue() != null || e.getNewValue() != null || e.getSource() != frame)
                throw new AssertionError("icon event");
            changes[0]++;
        });
        BufferedImage red = icon(8, Color.RED);
        BufferedImage green = icon(16, Color.GREEN);
        frame.setIconImage(red);
        frame.setIconImage(red);
        if (frame.getIconImages().size() != 1 || frame.getIconImage() != red)
            throw new AssertionError("single icon");
        frame.setIconImages(null);
        if (frame.getIconImage() != null) throw new AssertionError("cleared icons");
        ArrayList<Image> images = new ArrayList<>();
        images.add(red);
        images.add(green);
        images.add(icon(16, Color.BLUE));
        frame.setIconImages(images);
        images.clear();
        frame.getIconImages().clear();
        if (changes[0] != 4 || frame.getIconImage() != red || frame.getIconImages().size() != 3
                || frame.getIconImages().get(1) != green)
            throw new AssertionError("icon list snapshot");
        return red;
    }

    private void checkGlyphCodes(java.awt.font.FontRenderContext context) {
        Font plain = new Font("Dialog", Font.PLAIN, 20);
        java.awt.font.GlyphVector inkBounds = plain.deriveFont(17.25f).createGlyphVector(context, " O ");
        inkBounds.setGlyphPosition(0, new java.awt.geom.Point2D.Float(-100, -100));
        inkBounds.setGlyphPosition(1, new java.awt.geom.Point2D.Float(2.25f, 3.125f));
        inkBounds.setGlyphPosition(2, new java.awt.geom.Point2D.Float(100, 100));
        inkBounds.setGlyphTransform(1, java.awt.geom.AffineTransform.getRotateInstance(.45));
        java.awt.geom.Rectangle2D visible = inkBounds.getVisualBounds();
        java.awt.geom.Rectangle2D metric = inkBounds.getGlyphMetrics(1).getBounds2D();
        if (!visible.equals(inkBounds.getGlyphVisualBounds(1).getBounds2D())
                || !inkBounds.getGlyphVisualBounds(0).getBounds2D().isEmpty()
                || visible.getX() != metric.getX() + 2.25 || visible.getY() != metric.getY() + 3.125
                || visible.getWidth() != 780. / 64 || visible.getHeight() != 833. / 64)
            throw new AssertionError("rotated visual bounds");
        Font shear = plain.deriveFont(17.25f).deriveFont(
                java.awt.geom.AffineTransform.getShearInstance(.5, 0));
        java.awt.geom.Rectangle2D expectedInk = shear.createGlyphVector(context, "O").getVisualBounds();
        java.awt.font.TextLayout letter = new java.awt.font.TextLayout("O", shear, context);
        if (!expectedInk.equals(letter.getBounds())
                || !expectedInk.equals(letter.getBlackBoxBounds(0, 1).getBounds2D()))
            throw new AssertionError("sheared letter bounds");
        java.text.AttributedString mixedInk = new java.text.AttributedString("jOj");
        mixedInk.addAttribute(TextAttribute.FONT, plain);
        mixedInk.addAttribute(TextAttribute.FONT, shear, 1, 2);
        java.awt.font.TextLayout mixedLine = new java.awt.font.TextLayout(mixedInk.getIterator(), context);
        if (mixedLine.getBlackBoxBounds(2, 1).getBounds2D().getWidth() != expectedInk.getWidth())
            throw new AssertionError("sheared run bounds");
        HashMap<TextAttribute, Object> options = new HashMap<>();
        options.put(TextAttribute.KERNING, TextAttribute.KERNING_ON);
        options.put(TextAttribute.FONT, plain);
        float normalAV = new java.awt.font.TextLayout("AV", plain, context).getAdvance();
        if (new java.awt.font.TextLayout("AV", options, context).getAdvance() != normalAV
                || new java.awt.font.TextLayout("AV", Font.getFont(options), context).getAdvance() >= normalAV
                || !options.containsKey(TextAttribute.KERNING))
            throw new AssertionError("explicit font kerning");
        options.remove(TextAttribute.FONT);
        options.put(TextAttribute.TRACKING, .125f);
        Font tracked = plain.deriveFont(options);
        java.awt.font.GlyphVector shaped = tracked.layoutGlyphVector(context, "AV".toCharArray(), 0, 2, 0);
        java.awt.font.GlyphVector direct = tracked.createGlyphVector(context, shaped.getGlyphCodes(0, 2, null));
        double natural = plain.createGlyphVector(context, "A").getGlyphPosition(1).getX();
        if (Math.abs(direct.getGlyphPosition(1).getX() - natural - 2.5) > .01
                || shaped.getGlyphPosition(1).getX() >= direct.getGlyphPosition(1).getX())
            throw new AssertionError("initial tracking and kerning");
        shaped.performDefaultLayout();
        if (!shaped.equals(direct) || (shaped.getLayoutFlags()
                & java.awt.font.GlyphVector.FLAG_HAS_POSITION_ADJUSTMENTS) == 0)
            throw new AssertionError("default tracking");
        shaped.setGlyphTransform(0, java.awt.geom.AffineTransform.getScaleInstance(2, 1));
        shaped.performDefaultLayout();
        if (Math.abs(shaped.getGlyphPosition(1).getX() - natural * 2 - 2.5) > .01)
            throw new AssertionError("transformed glyph tracking");
        Font rotated = tracked.deriveFont(java.awt.geom.AffineTransform.getQuadrantRotateInstance(1));
        java.awt.font.GlyphVector vertical = rotated.layoutGlyphVector(context, "AV".toCharArray(), 0, 2, 0);
        if (vertical.getGlyphPosition(1).getX() >= 0 || vertical.getGlyphPosition(1).getY() != 0)
            throw new AssertionError("rotated kerning");
        vertical.performDefaultLayout();
        if (vertical.getGlyphPosition(1).getX() != 0
                || Math.abs(vertical.getGlyphPosition(1).getY() - natural - 2.5) > .01)
            throw new AssertionError("rotated default layout");
        int[] codes = {-1, 0xffff};
        java.awt.font.GlyphVector vector = font.createGlyphVector(context, codes);
        java.awt.font.GlyphVector missing = font.createGlyphVector(context,
                new int[]{font.getMissingGlyphCode(), 0xffff});
        if (vector.getGlyphCode(0) != -1 || !vector.equals(missing)
                || !vector.getGlyphOutline(1).getBounds().isEmpty())
            throw new AssertionError("glyph validation");
        codes[0] = font.createGlyphVector(context, "A").getGlyphCode(0);
        if (vector.getGlyphCode(0) != codes[0] || vector.getGlyphCodes(0, 2, null)[0] != codes[0])
            throw new AssertionError("glyph code array");
        BufferedImage pixels = new BufferedImage(64, 32, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g = pixels.createGraphics();
        g.setColor(Color.BLACK);
        g.drawGlyphVector(vector, 2, 24);
        g.drawGlyphVector(missing, 34, 24);
        g.dispose();
        int ink = 0;
        for (int y = 0; y < 32; y++) {
            for (int x = 0; x < 32; x++) {
                int value = pixels.getRGB(x, y);
                if (value != pixels.getRGB(x + 32, y))
                    throw new AssertionError("glyph drawing changed");
                if (value != 0) ink++;
            }
        }
        if (ink == 0) throw new AssertionError("missing glyph not drawn");
    }

    private void open() {
        System.setProperty("java.awt.Window.locationByPlatform", "true");
        Frame frame = new Frame("Text measurement");
        System.clearProperty("java.awt.Window.locationByPlatform");
        if (!frame.isLocationByPlatform()) throw new AssertionError("platform property");
        frame.setLayout(new FlowLayout());
        frame.setCursor(Cursor.getPredefinedCursor(Cursor.CROSSHAIR_CURSOR));
        frame.add(status);
        frame.add(sample);
        if (!frame.isValidateRoot() || !frame.isOpaque() || sample.isOpaque() ||
                frame.getLocale() != java.util.Locale.getDefault()) throw new AssertionError("initial state");
        frame.setLocale(java.util.Locale.JAPAN);
        if (sample.getAccessibleContext().getLocale() != java.util.Locale.JAPAN)
            throw new AssertionError("inherited locale");
        sample.setLocale(java.util.Locale.FRANCE);
        if (sample.getLocale() != java.util.Locale.FRANCE) throw new AssertionError();
        sample.setLocale(null);
        if (sample.getLocale() != java.util.Locale.JAPAN) throw new AssertionError();
        if (sample.isCursorSet() || sample.getCursor() != frame.getCursor()) throw new AssertionError();
        style.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
        style.setForeground(new Color(12, 34, 56));
        style.setBackground(new Color(210, 230, 250));
        HashMap<TextAttribute, Object> attributes = new HashMap<>();
        attributes.put(TextAttribute.WIDTH, TextAttribute.WIDTH_CONDENSED);
        attributes.put(TextAttribute.SUPERSCRIPT, TextAttribute.SUPERSCRIPT_SUPER);
        style.setFont(font.deriveFont(attributes));
        Font raised = sample.getFont();
        if (!raised.isTransformed() || !raised.hasLayoutAttributes() ||
                raised.getTransform().getScaleX() != 0.5 ||
                raised.getTransform().getTranslateY() != -7.5) throw new AssertionError();
        java.awt.font.FontRenderContext context = new java.awt.font.FontRenderContext(null, true, true);
        checkGlyphCodes(context);
        java.awt.font.TextLayout accent = new java.awt.font.TextLayout("e\u0301", font, context);
        Shape mark = accent.getBlackBoxBounds(2, 1);
        if (!(mark instanceof java.awt.geom.GeneralPath) || mark.getBounds2D().isEmpty()
                || !mark.getBounds2D().equals(accent.getBlackBoxBounds(0, 1).getBounds2D()))
            throw new AssertionError("combining mark bounds");
        java.awt.font.LineMetrics baseLines = font.getLineMetrics("x", context);
        java.awt.font.LineMetrics highLines = raised.getLineMetrics("x", context);
        java.awt.font.LineMetrics rotatedLines = font.deriveFont(
                java.awt.geom.AffineTransform.getRotateInstance(Math.PI / 2)).getLineMetrics("x", context);
        for (Font firstFont : new Font[]{raised, font.deriveFont(
                java.awt.geom.AffineTransform.getQuadrantRotateInstance(1))}) {
            float[] expectedOffsets = firstFont.getLineMetrics("x", context).getBaselineOffsets();
            java.text.AttributedString runs = new java.text.AttributedString("xx ab");
            runs.addAttribute(TextAttribute.FONT, firstFont, 0, 3);
            runs.addAttribute(TextAttribute.FONT, font, 3, 5);
            java.awt.font.TextMeasurer measure = new java.awt.font.TextMeasurer(runs.getIterator(), context);
            for (java.awt.font.TextLayout layout : new java.awt.font.TextLayout[]{
                    new java.awt.font.TextLayout("xx", firstFont, context), measure.getLayout(3, 5)}) {
                float[] actualOffsets = layout.getBaselineOffsets();
                for (int i = 0; i < 3; i++)
                    if (actualOffsets[i] != expectedOffsets[i]) throw new AssertionError("paragraph baseline");
            }
        }
        if (highLines.getUnderlineThickness() != baseLines.getUnderlineThickness()
                || highLines.getStrikethroughThickness() != baseLines.getStrikethroughThickness()
                || highLines.getUnderlineOffset() != baseLines.getUnderlineOffset() - 7.5f
                || highLines.getStrikethroughOffset() != baseLines.getStrikethroughOffset() - 7.5f
                || rotatedLines.getUnderlineThickness() != baseLines.getUnderlineThickness()
                || rotatedLines.getStrikethroughThickness() != baseLines.getStrikethroughThickness())
            throw new AssertionError("transformed decoration metrics");
        java.awt.font.FontRenderContext scaled = new java.awt.font.FontRenderContext(
                java.awt.geom.AffineTransform.getScaleInstance(2, 2), true, true);
        java.awt.image.BufferedImage stamp = new java.awt.image.BufferedImage(6, 4,
                java.awt.image.BufferedImage.TYPE_INT_ARGB);
        stamp.setRGB(2, 1, Color.GREEN.getRGB());
        HashMap<TextAttribute, Object> replacement = new HashMap<>();
        replacement.put(TextAttribute.CHAR_REPLACEMENT,
                new java.awt.font.ImageGraphicAttribute(stamp, 0, 1, 2));
        java.awt.font.TextLayout icon = new java.awt.font.TextLayout("!", replacement, context);
        if (!icon.getPixelBounds(null, 10, 5).equals(new Rectangle(11, 4, 1, 1)))
            throw new AssertionError("transparent replacement margins");
        java.text.AttributedString caption = new java.text.AttributedString("# A B ");
        caption.addAttribute(TextAttribute.FONT, font);
        caption.addAttribute(TextAttribute.CHAR_REPLACEMENT, replacement.get(TextAttribute.CHAR_REPLACEMENT), 0, 1);
        caption.addAttribute(TextAttribute.CHAR_REPLACEMENT, replacement.get(TextAttribute.CHAR_REPLACEMENT), 5, 6);
        java.awt.font.TextLayout original = new java.awt.font.TextLayout(caption.getIterator(), context);
        java.awt.font.TextLayout wider = original.getJustifiedLayout(original.getVisibleAdvance() + 24);
        java.awt.font.TextHitInfo startA = java.awt.font.TextHitInfo.leading(2);
        if (Math.abs(wider.getAdvance() - wider.getVisibleAdvance() - icon.getAdvance()) > 0.01
                || Math.abs(wider.getCaretInfo(startA)[2] - original.getCaretInfo(startA)[2] - 8) > 0.01
                || Math.abs(wider.getBlackBoxBounds(5, 6).getBounds2D().getX()
                        - original.getBlackBoxBounds(5, 6).getBounds2D().getX() - 24) > 0.01)
            throw new AssertionError("image spacing");
        java.text.AttributedString highlighted = new java.text.AttributedString("    ");
        highlighted.addAttribute(TextAttribute.FONT, font);
        for (Color bg : new Color[] { Color.BLUE, Color.WHITE }) {
            highlighted.addAttribute(TextAttribute.BACKGROUND, bg, 1, 3);
            java.awt.font.TextLayout run = new java.awt.font.TextLayout(highlighted.getIterator(), context);
            Rectangle ink = run.getPixelBounds(null, 5, 12);
            if (ink.isEmpty() != bg.equals(Color.WHITE)) throw new AssertionError("background ink");
        }
        Font crossed = font.deriveFont(java.util.Collections.singletonMap(
                TextAttribute.STRIKETHROUGH, TextAttribute.STRIKETHROUGH_ON));
        Font lowered = crossed.deriveFont(java.util.Collections.singletonMap(
                TextAttribute.SUPERSCRIPT, TextAttribute.SUPERSCRIPT_SUB));
        java.awt.geom.Rectangle2D blank = new java.awt.font.TextLayout("   ", lowered, context).getBounds();
        if (blank.getWidth() <= 0 || blank.getHeight() != 0) throw new AssertionError("subscript strike bounds");
        java.awt.geom.AffineTransform tilt = java.awt.geom.AffineTransform.getRotateInstance(0.35);
        java.awt.geom.Rectangle2D upright = new java.awt.font.TextLayout("Ij", font, context).getBounds();
        java.awt.geom.Rectangle2D expectedBox = tilt.createTransformedShape(upright).getBounds2D();
        java.awt.geom.Rectangle2D tilted = new java.awt.font.TextLayout("Ij", font.deriveFont(tilt), context).getBounds();
        if (Math.abs(expectedBox.getWidth() - tilted.getWidth()) > 0.01
                || Math.abs(expectedBox.getHeight() - tilted.getHeight()) > 0.01)
            throw new AssertionError("rotated component bounds");
        Shape joined = new java.awt.font.TextLayout("II", crossed, context).getOutline(null);
        java.awt.geom.PathIterator segments = joined.getPathIterator(null);
        int contours = 0;
        double[] coords = new double[6];
        while (!segments.isDone()) {
            if (segments.currentSegment(coords) == java.awt.geom.PathIterator.SEG_MOVETO) contours++;
            segments.next();
        }
        if (contours != 1) throw new AssertionError("strikethrough outline");
        java.awt.font.TextLayout measuredLine = new java.awt.font.TextLayout("Test", font, context);
        Rectangle doubled = measuredLine.getPixelBounds(scaled, 0, 0);
        Rectangle shifted = measuredLine.getPixelBounds(scaled, 2, -3);
        Rectangle glyphs = font.createGlyphVector(context, "Test").getPixelBounds(scaled, 2, -3);
        if (doubled.height <= measuredLine.getPixelBounds(null, 0, 0).height
                || shifted.x != doubled.x + 2 || shifted.y != doubled.y - 3
                || glyphs.x != doubled.x + 4 || glyphs.y != doubled.y - 6)
            throw new AssertionError();
        // With integer advances the same grid-fitted outlines are used for
        // grayscale and LCD bounds. Only the sampling axis gains a margin.
        java.awt.font.FontRenderContext gray = new java.awt.font.FontRenderContext(null, true, false);
        java.awt.font.FontRenderContext horizontalLcd = new java.awt.font.FontRenderContext(
                null, RenderingHints.VALUE_TEXT_ANTIALIAS_LCD_HRGB,
                RenderingHints.VALUE_FRACTIONALMETRICS_OFF);
        java.awt.font.FontRenderContext verticalLcd = new java.awt.font.FontRenderContext(
                null, RenderingHints.VALUE_TEXT_ANTIALIAS_LCD_VBGR,
                RenderingHints.VALUE_FRACTIONALMETRICS_OFF);
        Rectangle plainInk = font.createGlyphVector(gray, "I").getPixelBounds(null, 0, 0);
        Rectangle hInk = font.createGlyphVector(horizontalLcd, "I").getGlyphPixelBounds(0, null, 0, 0);
        Rectangle vInk = new java.awt.font.TextLayout("I", font, verticalLcd).getPixelBounds(null, 0, 0);
        if (hInk.width <= plainInk.width || hInk.height != plainInk.height ||
                vInk.height <= plainInk.height || vInk.width != plainInk.width)
            throw new AssertionError();
        Font rotated = font.deriveFont(java.awt.geom.AffineTransform.getQuadrantRotateInstance(1));
        java.awt.font.TextLayout vertical = new java.awt.font.TextLayout("Test", rotated, context);
        java.awt.font.LayoutPath path = vertical.getLayoutPath();
        java.awt.geom.Point2D point = new java.awt.geom.Point2D.Double(7, 3);
        path.pathToPoint(point, false, point);
        // Projecting through the segment length rounds 7 to 7.000000000000001
        // for the Monospaced strike on OpenJDK 25.
        if (point.getX() != -3 || point.getY() != 7 || path.pointToPath(point, point)
                || !(Math.abs(point.getX() - 7) <= 1e-14) || point.getY() != 3) throw new AssertionError();
        point.setLocation(7, 3);
        java.awt.font.TextLayout emptyRun = new java.awt.font.TextLayout("\u200b", rotated, context);
        java.awt.font.LayoutPath emptyPath = emptyRun.getLayoutPath();
        emptyPath.pathToPoint(point, true, point);
        if (emptyRun.getAdvance() != 0 || point.getX() != -3 || point.getY() != 7
                || !emptyPath.pointToPath(point, point) || point.getX() != 7 || point.getY() != 3)
            throw new AssertionError("zero-width baseline");
        Font reversed = font.deriveFont(java.awt.geom.AffineTransform.getQuadrantRotateInstance(2));
        java.text.AttributedString folded = new java.text.AttributedString("AAAA");
        folded.addAttribute(TextAttribute.FONT, font, 0, 2);
        folded.addAttribute(TextAttribute.FONT, reversed, 2, 4);
        java.awt.font.TextLayout overlap = new java.awt.font.TextLayout(folded.getIterator(), context);
        java.awt.font.LayoutPath foldedPath = overlap.getLayoutPath();
        point.setLocation(3, 2);
        if (foldedPath.pointToPath(point, point) || point.getY() != -2
                || Math.abs(point.getX() - (overlap.getAdvance() - 3)) > .001
                || overlap.hitTestChar(3, 2).getInsertionIndex() != 4)
            throw new AssertionError("folded baseline");
        foldedPath.pathToPoint(point, false, point);
        if (Math.abs(point.getX() - 3) > .001 || point.getY() != 2)
            throw new AssertionError("folded baseline inverse");
        vertical.hitToPoint(java.awt.font.TextHitInfo.leading(4), point);
        if (point.getX() != 0 || point.getY() != vertical.getAdvance()
                || vertical.hitTestChar(0, (float)point.getY()).getInsertionIndex() != 4)
            throw new AssertionError();
        Font slanted = font.deriveFont(java.awt.geom.AffineTransform.getShearInstance(-0.3, 0));
        java.awt.font.TextLayout line = new java.awt.font.TextLayout("Test", slanted, context);
        float[] caret = line.getCaretInfo(java.awt.font.TextHitInfo.leading(1));
        if (Math.abs(slanted.getItalicAngle() - 0.3) > 0.001 ||
                Math.abs(caret[1] - 0.3) > 0.001 || caret[2] <= caret[4]) throw new AssertionError();
        if (!line.hitTestChar(caret[0] / 2, -15).isLeadingEdge() ||
                line.hitTestChar(caret[0] / 2, 4).isLeadingEdge()) throw new AssertionError();
        Rectangle clip = new Rectangle(10, 0, 6, 20);
        if (line.hitTestChar(9, 0, clip).getInsertionIndex() != 0 ||
                line.hitTestChar(16, 0, clip).getInsertionIndex() != 4) throw new AssertionError();
        java.awt.font.TextLayout controls = new java.awt.font.TextLayout("A\tB", font, context);
        int[] selected = controls.getLogicalRangesForVisualSelection(
                java.awt.font.TextHitInfo.leading(1), java.awt.font.TextHitInfo.leading(2));
        if (controls.getNextRightHit(0).getInsertionIndex() != 1 ||
                controls.getNextLeftHit(2).getInsertionIndex() != 1 ||
                selected.length != 2 || selected[0] != 1 || selected[1] != 2 ||
                Math.abs(controls.getAdvance() - font.getStringBounds("AB", context).getWidth()) > 0.01)
            throw new AssertionError();
        Rectangle selection = new Rectangle(-5, -20, 85, 30);
        java.awt.font.TextLayout bidi = new java.awt.font.TextLayout("AאבB", font, context);
        int[] calls = {0};
        java.awt.font.TextLayout.CaretPolicy before = new java.awt.font.TextLayout.CaretPolicy() {
            public java.awt.font.TextHitInfo getStrongCaret(java.awt.font.TextHitInfo first,
                    java.awt.font.TextHitInfo second, java.awt.font.TextLayout layout) {
                calls[0]++;
                return java.awt.font.TextHitInfo.trailing(second.getCharIndex());
            }
        };
        Shape[] primary = bidi.getCaretShapes(1);
        Shape[] custom = bidi.getCaretShapes(3, selection, before);
        if (line.getCaretShapes(1, selection, before)[1] != null || calls[0] != 1
                || primary[0].getBounds2D().getX() >= primary[1].getBounds2D().getX()
                || custom[0].getBounds2D().getX() >= custom[1].getBounds2D().getX())
            throw new AssertionError("bidirectional caret order");
        java.text.AttributedString numbers = new java.text.AttributedString("!ب 12345!");
        Font digitFont = new Font("Dialog", Font.PLAIN, 20);
        java.text.StringCharacterIterator scan = new java.text.StringCharacterIterator("!A😀B!", 1, 5, 4);
        if (digitFont.canDisplayUpTo(scan, 1, 3) != -1 || scan.getIndex() != 4
                || digitFont.canDisplayUpTo(scan, 1, 1) != -1 || scan.getIndex() != 1
                || digitFont.createGlyphVector(context, scan).getNumGlyphs() != 4 || scan.getIndex() != 5)
            throw new AssertionError("font iterator position");
        scan = new java.text.StringCharacterIterator("A\uffffB");
        if (digitFont.canDisplayUpTo(scan, 0, 3) != 1 || scan.getIndex() != 1
                || digitFont.createGlyphVector(context, scan).getGlyphCode(2) != 0 || scan.getIndex() != 1)
            throw new AssertionError("font iterator stop");
        java.awt.font.GlyphVector invalidUnits = digitFont.createGlyphVector(context,
                new char[]{'\ud800', '\ufffd', '\udc00'});
        if (invalidUnits.getGlyphCode(0) != digitFont.getMissingGlyphCode()
                || invalidUnits.getGlyphCode(2) != digitFont.getMissingGlyphCode()
                || invalidUnits.getGlyphCode(1) == digitFont.getMissingGlyphCode())
            throw new AssertionError("unpaired surrogates");
        char[] joining = "ببب".toCharArray();
        int rtlFlags = Font.LAYOUT_RIGHT_TO_LEFT;
        java.awt.font.GlyphVector whole = digitFont.layoutGlyphVector(context, joining, 0, 3, rtlFlags);
        java.awt.font.GlyphVector middle = digitFont.layoutGlyphVector(context, joining, 1, 2, rtlFlags);
        if (middle.getNumGlyphs() != 1 || middle.getGlyphCharIndex(0) != 0
                || middle.getGlyphCode(0) != whole.getGlyphCode(1)
                || middle.getGlyphCode(0) == digitFont.createGlyphVector(context, "ب").getGlyphCode(0))
            throw new AssertionError("contextual glyph");
        java.text.AttributedString colored = new java.text.AttributedString("ببب");
        colored.addAttribute(TextAttribute.FONT, digitFont);
        colored.addAttribute(TextAttribute.FOREGROUND, Color.BLUE, 1, 2);
        if (Math.abs(new java.awt.font.TextLayout(colored.getIterator(), context).getAdvance()
                - new java.awt.font.TextLayout("ببب", digitFont, context).getAdvance()) > .01f)
            throw new AssertionError("joining across colors");
        java.awt.font.TextMeasurer joiningMeasure = new java.awt.font.TextMeasurer(colored.getIterator(), context);
        float middleWidth = (float)middle.getGlyphPosition(1).getX();
        if (Math.abs(joiningMeasure.getAdvanceBetween(1, 2) - middleWidth) > .01f
                || Math.abs(joiningMeasure.getLayout(1, 2).getAdvance() - middleWidth) > .01f)
            throw new AssertionError("joining across line boundaries");
        numbers.addAttribute(TextAttribute.FONT, digitFont);
        numbers.addAttribute(TextAttribute.FOREGROUND, Color.BLUE, 4, 6);
        numbers.addAttribute(TextAttribute.NUMERIC_SHAPING,
                java.awt.font.NumericShaper.getContextualShaper(java.awt.font.NumericShaper.ARABIC));
        java.awt.font.TextMeasurer digitMeasure = new java.awt.font.TextMeasurer(
                numbers.getIterator(null, 1, 8), context);
        java.awt.font.LineBreakMeasurer digitWrap = new java.awt.font.LineBreakMeasurer(
                numbers.getIterator(null, 1, 8), context);
        digitWrap.setPosition(3);
        float arabicWidth = new java.awt.font.TextLayout("١٢٣٤٥", digitFont, context).getAdvance();
        if (Math.abs(digitMeasure.getAdvanceBetween(3, 8) - arabicWidth) > .01f
                || Math.abs(digitWrap.nextLayout(1000).getAdvance() - arabicWidth) > .01f
                || numbers.getIterator().setIndex(3) != '1')
            throw new AssertionError("paragraph numeric shaping");
        java.text.AttributedString rtlParagraph = new java.text.AttributedString("אב abc גד");
        rtlParagraph.addAttribute(TextAttribute.FONT, font);
        java.awt.font.TextLayout part = new java.awt.font.TextMeasurer(rtlParagraph.getIterator(), context).getLayout(3, 6);
        if (part.isLeftToRight() || part.getCharacterLevel(0) != 2
                || part.getCharacterLevel(-1) != 1 || part.getCharacterLevel(3) != 1)
            throw new AssertionError("paragraph direction");
        java.text.AttributedString paragraph = new java.text.AttributedString(">ab   cd<");
        paragraph.addAttribute(TextAttribute.FONT, font);
        java.text.BreakIterator breaks = java.text.BreakIterator.getCharacterInstance();
        java.awt.font.LineBreakMeasurer wrap = new java.awt.font.LineBreakMeasurer(
                paragraph.getIterator(null, 1, 8), breaks, context);
        float word = new java.awt.font.TextLayout("ab", font, context).getAdvance();
        if (breaks.getText().getBeginIndex() != 1 || breaks.getText().getEndIndex() != 8
                || wrap.nextOffset(word - .004f) != 4 || wrap.getPosition() != 1
                || wrap.nextLayout(word + .1f).getCharacterCount() != 3 || wrap.getPosition() != 4)
            throw new AssertionError("line boundaries");
        java.text.AttributedString spaced = new java.text.AttributedString("aaaa");
        spaced.addAttribute(TextAttribute.FONT, font.deriveFont(
                java.util.Collections.singletonMap(TextAttribute.TRACKING, .125f)));
        java.awt.font.TextMeasurer tm = new java.awt.font.TextMeasurer(spaced.getIterator(), context);
        float two = tm.getAdvanceBetween(0, 2) - 1f;
        java.awt.font.LineBreakMeasurer tracked = new java.awt.font.LineBreakMeasurer(
                spaced.getIterator(), java.text.BreakIterator.getCharacterInstance(), context);
        if (tm.getLineBreakIndex(1, two) != 3 || tracked.nextOffset(two) != 2
                || tracked.nextLayout(two).getCharacterCount() != 2)
            throw new AssertionError("line-end tracking");
        Shape cursor = line.getCaretShapes(1, selection)[0];
        if (!(cursor instanceof java.awt.geom.GeneralPath)
                || cursor.getPathIterator(null).getWindingRule() != java.awt.geom.PathIterator.WIND_EVEN_ODD
                || !(line.getLogicalHighlightShape(1, 3) instanceof java.awt.geom.GeneralPath))
            throw new AssertionError("selection paths");
        ((java.awt.geom.GeneralPath)cursor).reset();
        if (line.getCaretShape(java.awt.font.TextHitInfo.leading(1)).getPathIterator(null).isDone())
            throw new AssertionError("shared caret path");
        if (!line.getLogicalHighlightShape(0, 4, selection).contains(-2, -1) ||
                !line.getVisualHighlightShape(java.awt.font.TextHitInfo.leading(0),
                        java.awt.font.TextHitInfo.trailing(3), selection).contains(77, 0))
            throw new AssertionError();
        float[] end = line.getCaretInfo(java.awt.font.TextHitInfo.leading(4));
        if (Math.abs(line.getAdvance() - end[2]) > 0.001 || end[2] <= end[0])
            throw new AssertionError();
        java.text.AttributedString pair = new java.text.AttributedString("AB");
        pair.addAttribute(TextAttribute.FONT, slanted, 0, 1);
        pair.addAttribute(TextAttribute.FONT, font, 1, 2);
        java.awt.font.TextLayout mixed = new java.awt.font.TextLayout(pair.getIterator(), context);
        float[] a = mixed.getCaretInfo(java.awt.font.TextHitInfo.trailing(0));
        float[] b = mixed.getCaretInfo(java.awt.font.TextHitInfo.leading(1));
        if (Math.abs(a[2] - b[2]) > 0.02 || b[4] <= a[4]) throw new AssertionError();
        double width = raised.getStringBounds("Test", context).getWidth();
        if (Math.abs(width / font.getStringBounds("Test", context).getWidth() - 0.5) > 0.002 ||
                raised.createGlyphVector(context, "Test").getGlyphPosition(0).getY() != -7.5)
            throw new AssertionError();
        style.setFont(font);
        if (style.getCursor().getType() != Cursor.HAND_CURSOR || sample.getCursor() != style.getCursor()
                || sample.getFont() != font || style.getForeground() != sample.getForeground())
            throw new AssertionError();
        Button measure = new Button("Measure");
        Image small = icons(frame);
        measure.addActionListener(e -> {
            frame.setIconImage(measured ? null : small);
            change();
        });
        frame.add(measure);
        Panel options = new Panel();
        Button transform = new Button("Transform");
        Checkbox enabled = new Checkbox("Enabled");
        options.add(transform);
        options.add(enabled);
        frame.add(options);
        transform.addActionListener(e -> {
            if (options.isFontSet()) {
                options.setFont(null);
                style.setFont(font);
                status.setText("Restored");
                return;
            }
            HashMap<TextAttribute, Object> captionStyle = new HashMap<>();
            captionStyle.put(TextAttribute.TRACKING, .125f);
            captionStyle.put(TextAttribute.FOREGROUND, Color.BLUE);
            captionStyle.put(TextAttribute.BACKGROUND, Color.YELLOW);
            captionStyle.put(TextAttribute.STRIKETHROUGH, TextAttribute.STRIKETHROUGH_ON);
            captionStyle.put(TextAttribute.UNDERLINE, TextAttribute.UNDERLINE_LOW_DASHED);
            Font spacedLabel = raised.deriveFont(captionStyle);
            options.setFont(spacedLabel);
            style.setFont(spacedLabel);
            FontMetrics fm = style.getFontMetrics(spacedLabel);
            if (fm.getMaxAdvance() <= 0 || fm.getMaxCharBounds(null).getWidth() <= 0 ||
                    !fm.getStringBounds("Test", null).equals(
                            spacedLabel.getStringBounds("Test", fm.getFontRenderContext())))
                throw new AssertionError();
            int advance = fm.stringWidth(sample.getText());
            int w = fm.charWidth('W');
            if (fm.stringWidth(sample.getText()) != advance || fm.getWidths()['W'] != w)
                throw new AssertionError();
            status.setText("Scaled " + advance + " " + w + " " + fm.getAscent() + " " + fm.getDescent());
        });
        Container layers = new Container() {
            public void paint(Graphics g) {
                g.setColor(Color.RED);
                g.fillRect(0, 0, 12, 12);
                super.paint(g);
            }
        };
        Component dot = new Component() {
            public void paint(Graphics g) {
                g.setColor(Color.BLUE);
                g.fillRect(0, 0, 4, 4);
            }
        };
        layers.setPreferredSize(new Dimension(12, 12));
        dot.setBounds(2, 2, 4, 4);
        layers.add(dot);
        frame.add(layers);
        Button shape = new Button("Features");
        Label example = new Label("AVAV ffi ffi");
        Font serif = new Font("DejaVu Serif", Font.PLAIN, 32);
        example.setFont(serif);
        example.setForeground(new Color(12, 34, 56));
        shape.addActionListener(e -> {
            shadeMode = colorMode = underline = 0;
            features = (features + 1) % 6;
            int flags = Math.min(3, features);
            HashMap<TextAttribute, Object> settings = new HashMap<>();
            if ((flags & 1) != 0) settings.put(TextAttribute.KERNING, TextAttribute.KERNING_ON);
            if ((flags & 2) != 0) settings.put(TextAttribute.LIGATURES, TextAttribute.LIGATURES_ON);
            if (features == 4) settings.put(TextAttribute.TRACKING, .125f);
            if (features == 5) settings.put(TextAttribute.TRACKING, -.0625f);
            Font featureFont;
            if (features == 0) {
                settings.put(TextAttribute.KERNING, 0);
                settings.put(TextAttribute.LIGATURES, 0);
                settings.put(TextAttribute.TRACKING, null);
                featureFont = example.getFont().deriveFont(settings);
                if (featureFont.hasLayoutAttributes() || !featureFont.getAttributes().containsKey(TextAttribute.KERNING))
                    throw new AssertionError("reset shaping");
            } else {
                featureFont = serif.deriveFont(settings);
            }
            example.setFont(featureFont);
            int advance = example.getFontMetrics(featureFont).stringWidth(example.getText());
            status.setText("Features " + features + " width " + advance);
        });
        frame.add(shape);
        frame.add(example);
        Button lines = new Button("Underline");
        lines.addActionListener(e -> {
            underline = (underline + 1) % 4;
            Font decorated = underline == 0 ? serif : serif.deriveFont(
                    java.util.Collections.singletonMap(TextAttribute.UNDERLINE, underline + 2));
            example.setFont(decorated);
            shadeMode = colorMode = features = 0;
            status.setText("Underline " + underline);
        });
        frame.add(lines);
        BufferedImage tileImage = new BufferedImage(4, 4, BufferedImage.TYPE_INT_ARGB).getSubimage(1, 1, 2, 2);
        tileImage.setRGB(1, 0, Color.BLUE.getRGB());
        tileImage.setRGB(0, 1, Color.BLUE.getRGB());
        tileImage.setRGB(1, 1, Color.RED.getRGB());
        TexturePaint tile = new TexturePaint(tileImage, new Rectangle(8, 0, 64, 16));
        Button colors = new Button("Colors");
        colors.addActionListener(e -> {
            shadeMode = features = underline = 0;
            colorMode = (colorMode + 1) % 14;
            HashMap<TextAttribute, Object> paints = new HashMap<>();
            if (colorMode == 1 || colorMode == 2) {
                paints.put(TextAttribute.FOREGROUND, Color.BLUE);
                paints.put(TextAttribute.BACKGROUND, Color.YELLOW);
            }
            if (colorMode == 3) paints.put(TextAttribute.FOREGROUND, Color.YELLOW);
            if (colorMode >= 2 && colorMode <= 4)
                paints.put(TextAttribute.SWAP_COLORS, TextAttribute.SWAP_COLORS_ON);
            if (colorMode == 5) paints.put(TextAttribute.FOREGROUND, new Color(40, 60, 80, 128));
            if (colorMode == 6)
                paints.put(TextAttribute.FOREGROUND, new GradientPaint(24, 0, Color.RED, 96, 0, Color.BLUE));
            if (colorMode == 7) {
                paints.put(TextAttribute.FOREGROUND, new GradientPaint(0, 0, Color.RED, 32, 0, Color.BLUE, true));
                paints.put(TextAttribute.SWAP_COLORS, TextAttribute.SWAP_COLORS_ON);
            }
            if (colorMode == 8)
                paints.put(TextAttribute.BACKGROUND, new GradientPaint(64, 0, Color.RED, 32, 32, Color.BLUE));
            if (colorMode == 9)
                paints.put(TextAttribute.BACKGROUND, new GradientPaint(5, 5, Color.YELLOW, 5, 5, Color.BLUE));
            if (colorMode >= 10) {
                if (colorMode == 10) tileImage.setRGB(0, 0, Color.RED.getRGB());
                if (colorMode == 11) tileImage.setRGB(0, 0, new Color(255, 0, 0, 128).getRGB());
                if (colorMode == 12) tileImage.setRGB(0, 0, Color.RED.getRGB());
                paints.put(colorMode == 13 ? TextAttribute.FOREGROUND : TextAttribute.BACKGROUND,
                        colorMode == 12 ? new TexturePaint(tileImage, new Rectangle(8, 0, -64, 16)) : tile);
            }
            example.setFont(colorMode == 0 ? serif : serif.deriveFont(paints));
            if (!example.getForeground().equals(new Color(12, 34, 56))) throw new AssertionError();
            status.setText("Colors " + colorMode);
        });
        frame.add(colors);
        Button shades = new Button("Shades");
        shades.addActionListener(e -> {
            features = underline = colorMode = 0;
            shadeMode = (shadeMode + 1) % 6;
            example.setFont(shadedFont(serif));
            status.setText("Shades " + shadeMode);
        });
        frame.add(shades);
        frame.setSize(520, 280);
        frame.setVisible(true);
        if (frame.isLocationByPlatform() || frame.getX() != 0 || frame.getY() != 0)
            throw new AssertionError("first platform window");
        if (!sample.isOpaque() || sample.isDoubleBuffered()) throw new AssertionError("realized state");
    }

    private Font shadedFont(Font base) {
        if (shadeMode == 0) return base;
        float[] stops = {0, .5f, 1};
        Color[] palette = {Color.RED, Color.GREEN, Color.BLUE};
        Paint paint;
        switch (shadeMode) {
            case 2:
                paint = new LinearGradientPaint(new java.awt.geom.Point2D.Float(0, 0),
                        new java.awt.geom.Point2D.Float(32, 0), stops, palette,
                        MultipleGradientPaint.CycleMethod.REFLECT, MultipleGradientPaint.ColorSpaceType.LINEAR_RGB,
                        java.awt.geom.AffineTransform.getScaleInstance(2, 1));
                break;
            case 3:
                paint = new LinearGradientPaint(0, 0, 64, 0, stops, palette, MultipleGradientPaint.CycleMethod.REPEAT);
                break;
            case 4:
                palette[1] = new Color(0, 255, 0, 128);
                paint = new RadialGradientPaint(32, 3, 32, stops, palette);
                break;
            default:
                paint = new LinearGradientPaint(0, 0, 64, 0, stops, palette);
        }
        return base.deriveFont(java.util.Collections.singletonMap(
                shadeMode == 5 ? TextAttribute.FOREGROUND : TextAttribute.BACKGROUND, paint));
    }

    private static void checkMetricsStream(FontMetrics original) {
        try {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
                out.writeObject(original.getFont());
                out.writeObject(original);
            }
            try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
                Font font = (Font) in.readObject();
                FontMetrics restored = (FontMetrics) in.readObject();
                if (restored.getFont() != font || restored.getClass() != original.getClass()
                        || !restored.getFontRenderContext().equals(original.getFontRenderContext())
                        || restored.stringWidth("JavaWC") != original.stringWidth("JavaWC")
                        || restored.getAscent() != original.getAscent()
                        || restored.getDescent() != original.getDescent())
                    throw new AssertionError("restored metrics");
            }
        } catch (Exception e) {
            throw new AssertionError(e);
        }
    }

    private void change() {
        if (measured) {
            style.setFont(null);
            style.setForeground(null);
            style.setBackground(null);
            style.setCursor(null);
            if (style.getCursor().getType() != Cursor.CROSSHAIR_CURSOR || sample.isFontSet())
                throw new AssertionError();
            status.setText("Cleared");
        } else {
            FontMetrics metrics = style.getFontMetrics(style.getFont());
            int width = metrics.stringWidth(sample.getText());
            if (metrics.getFont() != font || width <= 0 || metrics.stringWidth("") != 0 ||
                    metrics.charsWidth(" JavaWC ".toCharArray(), 1, 6) != width ||
                    metrics.getAscent() <= 0 || metrics.getHeight() != metrics.getAscent() + metrics.getDescent())
                throw new AssertionError();
            int[] widths = metrics.getWidths();
            int w = widths['W'];
            widths['W'] = -1;
            if (w <= 0 || metrics.charWidth('W') != w || metrics.charWidth(87) != w)
                throw new AssertionError();
            checkMetricsStream(metrics);
            Graphics2D g = new BufferedImage(4, 4, BufferedImage.TYPE_INT_ARGB).createGraphics();
            g.scale(2, 2);
            g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON);
            checkMetricsStream(g.getFontMetrics(font));
            g.dispose();
            status.setText("Width " + width + " height " + metrics.getHeight());
        }
        measured = !measured;
    }
}
