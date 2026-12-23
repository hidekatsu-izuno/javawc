import java.awt.*;
import java.util.Locale;
import javax.accessibility.AccessibleComponent;

public class AwtStylesProbe {
    static class Control extends Canvas {
        public void enable(boolean enabled) {
            System.out.println("enable " + enabled);
            super.enable(enabled);
        }
        public void disable() {
            System.out.println("disable");
            super.disable();
        }
    }

    static void localeAndPeer() {
        Panel parent = new Panel();
        Control child = new Control();
        javax.accessibility.AccessibleContext context = child.getAccessibleContext();
        try {
            context.getLocale();
            throw new AssertionError();
        } catch (IllegalComponentStateException expected) {}
        parent.add(child);
        parent.setLocale(Locale.JAPAN);
        System.out.println(child.getLocale() == Locale.JAPAN && context.getLocale() == child.getLocale());
        child.addPropertyChangeListener("locale", event -> System.out.println(
                (event.getOldValue() == null) + " " + (event.getNewValue() == Locale.FRANCE)));
        child.setLocale(Locale.FRANCE);
        child.setLocale(Locale.FRANCE);
        parent.setLocale(Locale.GERMANY);
        System.out.println(context.getLocale() == Locale.FRANCE);
        child.setLocale(null);
        System.out.println(context.getLocale() == Locale.GERMANY);
        Panel other = new Panel();
        other.setLocale(Locale.US);
        other.add(child);
        System.out.println(context.getLocale() == Locale.US);
        child.setEnabled(false);
        System.out.println(child.isEnabled());
        child.enable();
        System.out.println(child.isEnabled());
        System.out.println(child.isDoubleBuffered() + " " + child.isOpaque() + " " + other.isValidateRoot());
        other.addNotify();
        System.out.println(child.isOpaque() + " " + other.isOpaque());
        other.removeNotify();
    }

    public static void main(String[] args) {
        localeAndPeer();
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
