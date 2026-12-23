import java.awt.*;
import java.awt.datatransfer.Clipboard;
import java.awt.font.TextAttribute;
import java.awt.im.InputMethodHighlight;
import java.awt.image.*;
import java.beans.*;
import java.net.URL;
import java.util.Map;
import java.util.Properties;

// Java 17's Toolkit can be subclassed without depending on internal peer types.
public class AwtDesktopPropertiesProbe extends Toolkit {
    private int initialized;
    private int loads;

    protected void initializeDesktopProperties() {
        initialized++;
        desktopProperties.put("initial", "start");
    }

    protected Object lazilyLoadDesktopProperty(String name) {
        loads++;
        return name.equals("lazy") ? "loaded" : null;
    }

    private void check() {
        if (initialized != 0 || !desktopProperties.isEmpty() || desktopPropsSupport == null)
            throw new AssertionError("initial state");
        PropertyChangeListener listener = e -> {
            if (e.getSource() != this) throw new AssertionError("wrong source");
            System.out.println(e.getPropertyName() + " " + e.getOldValue() + " " + e.getNewValue()
                    + " " + desktopProperties.get(e.getPropertyName()));
        };
        addPropertyChangeListener("lazy", listener);
        if (!"start".equals(getDesktopProperty("initial"))
                || !"loaded".equals(getDesktopProperty("lazy"))
                || !"loaded".equals(getDesktopProperty("lazy"))
                || getDesktopProperty("absent") != null || getDesktopProperty("absent") != null
                || initialized != 1 || loads != 3)
            throw new AssertionError("property cache");
        setDesktopProperty("lazy", new String("loaded"));
        setDesktopProperty("lazy", "changed");
        setDesktopProperty("lazy", null);
        setDesktopProperty("lazy", null);
        removePropertyChangeListener("lazy", listener);
        setDesktopProperty("lazy", "silent");
        if (desktopPropsSupport.hasListeners("lazy")) throw new AssertionError("remove");
        RenderingHints.Key key = RenderingHints.KEY_ANTIALIASING;
        RenderingHints hints = new RenderingHints(key, RenderingHints.VALUE_ANTIALIAS_ON);
        setDesktopProperty("awt.font.desktophints", hints);
        RenderingHints copy = (RenderingHints)getDesktopProperty("awt.font.desktophints");
        copy.put(key, RenderingHints.VALUE_ANTIALIAS_OFF);
        RenderingHints again = (RenderingHints)getDesktopProperty("awt.font.desktophints");
        if (again == hints || again == copy || again.get(key) != RenderingHints.VALUE_ANTIALIAS_ON)
            throw new AssertionError("mutable hints");
        setDesktopProperty("awt.dynamicLayoutSupported", Boolean.TRUE);
        if (getDesktopProperty("awt.dynamicLayoutSupported") != null || loads != 3)
            throw new AssertionError("dynamic capability");
        try {
            isDynamicLayoutSet();
            throw new AssertionError();
        } catch (HeadlessException expected) {}
        System.out.println("cache " + initialized + " " + loads);
    }

    public static void main(String[] args) {
        new AwtDesktopPropertiesProbe().check();
    }

    public Dimension getScreenSize() { return null; }
    public int getScreenResolution() { return 96; }
    public ColorModel getColorModel() { return null; }
    public String[] getFontList() { return new String[0]; }
    public FontMetrics getFontMetrics(Font f) { return null; }
    public void sync() {}
    public Image getImage(String file) { return null; }
    public Image getImage(URL url) { return null; }
    public Image createImage(String file) { return null; }
    public Image createImage(URL url) { return null; }
    public Image createImage(ImageProducer producer) { return null; }
    public Image createImage(byte[] b, int off, int len) { return null; }
    public boolean prepareImage(Image i, int w, int h, ImageObserver o) { return false; }
    public int checkImage(Image i, int w, int h, ImageObserver o) { return 0; }
    public PrintJob getPrintJob(Frame owner, String title, Properties options) { return null; }
    public void beep() {}
    public Clipboard getSystemClipboard() { return null; }
    protected EventQueue getSystemEventQueueImpl() { return null; }
    public boolean isModalityTypeSupported(Dialog.ModalityType t) { return false; }
    public boolean isModalExclusionTypeSupported(Dialog.ModalExclusionType t) { return false; }
    public Map<TextAttribute, ?> mapInputMethodHighlight(InputMethodHighlight h) { return null; }
}
