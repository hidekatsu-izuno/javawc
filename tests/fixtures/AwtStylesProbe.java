import java.awt.*;
import javax.accessibility.AccessibleComponent;

public class AwtStylesProbe {
    public static void main(String[] args) {
        try {
            new TextField("test").selectAll();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        try {
            new TextArea("test").insert("a", 0);
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        Panel parent = new Panel();
        Canvas child = new Canvas();
        parent.add(child);
        parent.setFont(new Font("Monospaced", Font.BOLD, 20));
        parent.setCursor(Cursor.getPredefinedCursor(Cursor.CROSSHAIR_CURSOR));
        parent.setForeground(Color.RED);
        parent.setBackground(Color.WHITE);
        AccessibleComponent style = child.getAccessibleContext().getAccessibleComponent();
        for (int i = 0; i < 3; i++) {
            System.out.println(child.isCursorSet() + " " + child.isFontSet() + " "
                    + child.isForegroundSet() + " " + child.isBackgroundSet());
            System.out.println(style.getCursor().getType() + " " + style.getFont().getSize()
                    + " " + style.getForeground().getRGB() + " " + style.getBackground().getRGB());
            FontMetrics metrics = style.getFontMetrics(style.getFont());
            System.out.println(metrics.getFont() == style.getFont() && metrics.stringWidth("Test") > 0);
            style.setFont(i == 0 ? new Font("Dialog", Font.PLAIN, 14) : null);
            style.setCursor(i == 0 ? Cursor.getPredefinedCursor(Cursor.HAND_CURSOR) : null);
            style.setForeground(i == 0 ? Color.BLUE : null);
            style.setBackground(i == 0 ? Color.GREEN : null);
        }
    }
}
