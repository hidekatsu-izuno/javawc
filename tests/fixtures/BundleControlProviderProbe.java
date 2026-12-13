import java.util.*;
import java.util.ResourceBundle.Control;
import java.util.spi.ResourceBundleControlProvider;

public class BundleControlProviderProbe {
    public static class Words extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][]{{"key", "class"}}; }
    }
    public static class Skip implements ResourceBundleControlProvider {
        public Skip() { System.out.println("init skip"); }
        public Control getControl(String base) {
            System.out.println("skip " + base);
            return null;
        }
    }
    public static class Select implements ResourceBundleControlProvider {
        public Select() { System.out.println("init select"); }
        public Control getControl(String base) {
            System.out.println("select " + base);
            if (base.equals("Rejected")) throw new IllegalStateException("rejected");
            if (base.equals("Virtual")) return new Control() {
                public ResourceBundle newBundle(String name, Locale locale, String format,
                                                ClassLoader loader, boolean reload) {
                    System.out.println("virtual " + (loader == BundleControlProviderProbe.class.getClassLoader()));
                    return new Words();
                }
            };
            return base.endsWith("$Words") ? Control.getControl(Control.FORMAT_PROPERTIES) : null;
        }
    }
    public static class Last implements ResourceBundleControlProvider {
        public Last() { System.out.println("init last"); }
        public Control getControl(String base) {
            System.out.println("last " + base);
            return null;
        }
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        String name = "BundleControlProviderProbe$Words";
        ClassLoader app = BundleControlProviderProbe.class.getClassLoader();
        Control classes = Control.getControl(Control.FORMAT_CLASS);
        System.out.println("explicit");
        System.out.println(ResourceBundle.getBundle(name, Locale.ROOT, classes).getString("key"));
        ResourceBundle.clearCache();
        System.out.println("default");
        ResourceBundle first = ResourceBundle.getBundle(name);
        System.out.println(first.getString("key"));
        System.out.println(first == ResourceBundle.getBundle(name, Locale.ROOT));
        System.out.println(first == ResourceBundle.getBundle(name, Locale.ROOT, app));
        ResourceBundle.clearCache(app);
        System.out.println(ResourceBundle.getBundle(name, Locale.ROOT, app, classes).getString("key"));
        System.out.println(ResourceBundle.getBundle("Other", Locale.ROOT).getString("key"));
        ClassLoader child = new ClassLoader(app) {};
        try {
            System.out.println(ResourceBundle.getBundle("Virtual", Locale.ROOT, child).getString("key"));
            System.out.println(ResourceBundle.getBundle("Virtual", Locale.ROOT).getString("key"));
        } catch (MissingResourceException e) { System.out.println("no provider"); }
        try {
            System.out.println(ResourceBundle.getBundle("Rejected").getString("key"));
        } catch (MissingResourceException e) { System.out.println("missing"); }
          catch (IllegalStateException e) { System.out.println(e.getMessage()); }
    }
}
