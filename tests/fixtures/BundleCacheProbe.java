import java.util.ListResourceBundle;
import java.util.Locale;
import java.util.MissingResourceException;
import java.util.ResourceBundle;
import java.util.ResourceBundle.Control;

public class BundleCacheProbe {
    public static class Words extends ListResourceBundle {
        protected Object[][] getContents() {
            return new Object[][] {{"source", "class"}};
        }
    }

    public static class Words_fr extends ListResourceBundle {
        protected Object[][] getContents() {
            return new Object[][] {{"language", "fr"}};
        }
    }

    private static final String BASE = "BundleCacheProbe$Words";
    private static final Control PROPERTIES = Control.getControl(Control.FORMAT_PROPERTIES);

    private static void compare(ResourceBundle a, ResourceBundle b) {
        System.out.println(a.getString("source") + " " + b.getString("source") + " " + (a == b));
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        ClassLoader app = BundleCacheProbe.class.getClassLoader();
        ResourceBundle a = ResourceBundle.getBundle(BASE);
        compare(a, ResourceBundle.getBundle(BASE, PROPERTIES));
        compare(a, ResourceBundle.getBundle(BASE, Locale.ROOT, app, PROPERTIES));

        Control unexpected = new Control() {
            public java.util.List<String> getFormats(String name) {
                throw new AssertionError("valid cache hit invoked getFormats");
            }
        };
        compare(a, ResourceBundle.getBundle(BASE, Locale.ROOT, unexpected));
        ResourceBundle child = ResourceBundle.getBundle(BASE, Locale.FRENCH, app);
        compare(child, ResourceBundle.getBundle(BASE, Locale.FRENCH, app, unexpected));

        ResourceBundle.clearCache(app);
        ResourceBundle b = ResourceBundle.getBundle(BASE, Locale.ROOT, PROPERTIES);
        compare(b, ResourceBundle.getBundle(BASE, Locale.ROOT));
        compare(b, ResourceBundle.getBundle(BASE, Locale.ROOT, app));
        ClassLoader other = new ClassLoader(app) {};
        ResourceBundle c = ResourceBundle.getBundle(BASE, Locale.ROOT, other);
        compare(b, c);
        compare(c, ResourceBundle.getBundle(BASE, Locale.ROOT, other, PROPERTIES));
        ResourceBundle.clearCache(other);
        compare(b, ResourceBundle.getBundle(BASE));
        compare(c, ResourceBundle.getBundle(BASE, Locale.ROOT, other, PROPERTIES));
        ResourceBundle.clearCache();
        compare(b, ResourceBundle.getBundle(BASE));
        compare(c, ResourceBundle.getBundle(BASE, Locale.ROOT, other));

        String absent = "missing.Bundle";
        try {
            ResourceBundle.getBundle(absent, Locale.ROOT);
            throw new AssertionError();
        } catch (MissingResourceException expected) { System.out.println("absent"); }
        Control factory = new Control() {
            public ResourceBundle newBundle(String name, Locale locale, String format,
                                             ClassLoader loader, boolean reload) {
                return new Words();
            }
        };
        try {
            System.out.println(ResourceBundle.getBundle(absent, Locale.ROOT, factory).getString("source"));
        } catch (MissingResourceException expected) { System.out.println("cached miss"); }
        ResourceBundle.clearCache();
        ResourceBundle custom = ResourceBundle.getBundle(absent, Locale.ROOT, factory);
        compare(custom, ResourceBundle.getBundle(absent, Locale.ROOT));

        Control expiring = new Control() {
            public long getTimeToLive(String name, Locale locale) { return 0; }
        };
        ResourceBundle.clearCache();
        ResourceBundle timed = ResourceBundle.getBundle(BASE, Locale.ROOT, expiring);
        compare(timed, ResourceBundle.getBundle(BASE));
    }
}
