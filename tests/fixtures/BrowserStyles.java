package demo;

import java.awt.*;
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
        style.setFont(font);
        if (style.getCursor().getType() != Cursor.HAND_CURSOR || sample.getCursor() != style.getCursor()
                || sample.getFont() != font || style.getForeground() != sample.getForeground())
            throw new AssertionError();
        Button measure = new Button("Measure");
        measure.addActionListener(e -> change());
        frame.add(measure);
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
