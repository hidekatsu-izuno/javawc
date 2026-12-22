package demo;

import java.awt.*;
import java.awt.font.TextAttribute;
import java.util.HashMap;
import javax.accessibility.AccessibleComponent;

public class BrowserStyles {
    private final Label status = new Label("Waiting");
    private final Label sample = new Label("JavaWC");
    private final AccessibleComponent style = sample.getAccessibleContext().getAccessibleComponent();
    private final Font font = new Font("Monospaced", Font.BOLD, 20);
    private boolean measured;

    public static void main(String[] args) { new BrowserStyles().open(); }

    private void open() {
        Frame frame = new Frame("Text measurement");
        frame.setLayout(new FlowLayout());
        frame.setCursor(Cursor.getPredefinedCursor(Cursor.CROSSHAIR_CURSOR));
        frame.add(status);
        frame.add(sample);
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
        java.awt.font.FontRenderContext scaled = new java.awt.font.FontRenderContext(
                java.awt.geom.AffineTransform.getScaleInstance(2, 2), true, true);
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
        if (point.getX() != -3 || point.getY() != 7 || path.pointToPath(point, point)
                || point.getX() != 7 || point.getY() != 3) throw new AssertionError();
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
        measure.addActionListener(e -> change());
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
            options.setFont(raised);
            style.setFont(raised);
            FontMetrics fm = style.getFontMetrics(raised);
            if (fm.getMaxAdvance() <= 0 || fm.getMaxCharBounds(null).getWidth() <= 0 ||
                    !fm.getStringBounds("Test", null).equals(
                            raised.getStringBounds("Test", fm.getFontRenderContext())))
                throw new AssertionError();
            int advance = fm.stringWidth(sample.getText());
            int w = fm.charWidth('W');
            if (fm.stringWidth(sample.getText()) != advance || fm.getWidths()['W'] != w)
                throw new AssertionError();
            status.setText("Scaled " + advance + " " + w + " " + fm.getAscent() + " " + fm.getDescent());
        });
        frame.setSize(520, 180);
        frame.setVisible(true);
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
            status.setText("Width " + width + " height " + metrics.getHeight());
        }
        measured = !measured;
    }
}
