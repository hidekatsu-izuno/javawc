import java.util.*;
import java.util.ResourceBundle.Control;

public class BundleLanguageProbe {
    public static class Words_iw_IL extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][]{{"value", "legacy class"}}; }
    }
    public static class Words_id extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][]{{"value", "modern class"}}; }
    }
    static class Relocated extends Control {
        public String toBundleName(String base, Locale locale) {
            return "data." + super.toBundleName(base, locale);
        }
    }
    static String value(ResourceBundle b) { return b == null ? "-" : b.getString("value"); }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.ROOT);
        ClassLoader loader = BundleLanguageProbe.class.getClassLoader();
        Control control = Control.getControl(Control.FORMAT_DEFAULT);
        String base = "BundleLanguageProbe$Words";
        for (String tag : new String[]{"he-IL", "id", "yi"}) {
            Locale locale = Locale.forLanguageTag(tag);
            System.out.println("locale " + locale);
            for (String format : Control.FORMAT_DEFAULT) {
                System.out.println(format + " " + value(control.newBundle(base, locale, format, loader, false)));
            }
            for (String name : new String[]{base, "Legacy", "Modern"}) {
                for (int mode = 0; mode < 3; mode++) {
                    ResourceBundle.clearCache(loader);
                    try {
                        ResourceBundle b = mode == 0 ? ResourceBundle.getBundle(name, locale)
                                : mode == 1 ? ResourceBundle.getBundle(name, locale, control)
                                : ResourceBundle.getBundle(name, locale, loader, control);
                        System.out.println(name + " " + b.getLocale() + " " + value(b));
                    } catch (MissingResourceException absent) { System.out.println(name + " -"); }
                }
            }
            System.out.println("moved " + value(new Relocated().newBundle("Words", locale,
                    "java.properties", loader, true)));
        }
        ClassLoader noUrls = new ClassLoader(loader) {
            public java.net.URL getResource(String name) { throw new AssertionError(name); }
            public java.io.InputStream getResourceAsStream(String name) { throw new AssertionError(name); }
        };
        String url = "demo://a.b";
        System.out.println(control.toResourceName(url, "properties"));
        for (boolean reload : new boolean[]{false, true}) {
            System.out.println(value(control.newBundle(url, Locale.ROOT, "java.properties", noUrls, reload)));
        }
        System.out.println(control.needsReload(url, Locale.ROOT, "java.properties", noUrls, new Words_id(), 1));
        try {
            control.newBundle("demo", Locale.ROOT, "custom", loader, false);
            throw new AssertionError();
        } catch (IllegalArgumentException invalid) { System.out.println(invalid.getMessage()); }
    }
}
