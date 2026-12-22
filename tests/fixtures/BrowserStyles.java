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
