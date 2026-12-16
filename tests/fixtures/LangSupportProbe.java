import java.lang.System.Logger;
import java.lang.System.LoggerFinder;
import java.util.ListResourceBundle;
import java.util.ResourceBundle;

public class LangSupportProbe {
    private static final class NamedSubset extends Character.Subset {
        NamedSubset(String name) { super(name); }
    }

    private static final class Capture extends LoggerFinder implements Logger {
        String name;
        Module module;

        public Logger getLogger(String name, Module module) {
            this.name = name;
            this.module = module;
            return this;
        }

        public String getName() { return name; }
        public boolean isLoggable(Level level) { return level == Level.INFO; }
        public void log(Level level, ResourceBundle bundle, String key, Object... args) {
            System.out.println(level + ":" + (bundle == null ? key : bundle.getString(key)));
        }
        public void log(Level level, ResourceBundle bundle, String key, Throwable thrown) {
            System.out.println(bundle.getString(key) + ":" + thrown.getMessage());
        }
    }

    private static final class Bundle extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][] {{"key", "translated"}}; }
    }

    public static void main(String[] args) {
        VirtualMachineError error = new UnknownError("lost");
        System.out.println(error + ":" + new UnknownError().getMessage());
        RuntimeException cause = new RuntimeException("cause");
        System.out.println(new LayerInstantiationException().getMessage());
        System.out.println(new LayerInstantiationException("layer").getMessage());
        System.out.println(new LayerInstantiationException(cause).getMessage());
        System.out.println(new LayerInstantiationException("layer", cause).getCause() == cause);

        NamedSubset subset = new NamedSubset("Letters");
        System.out.println(subset + ":" + subset.equals(subset) + ":" + subset.equals(new NamedSubset("Letters")));
        System.out.println(subset.hashCode() == System.identityHashCode(subset));
        try {
            new NamedSubset(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null subset");
        }

        Module module = LangSupportProbe.class.getModule();
        LoggerFinder finder = LoggerFinder.getLoggerFinder();
        System.out.println(finder == LoggerFinder.getLoggerFinder());
        System.out.println(finder.getLogger("probe", module).getName());
        System.out.println(finder.getLocalizedLogger("local", new Bundle(), module).getName());
        Capture custom = new Capture();
        Logger localized = custom.getLocalizedLogger("custom", new Bundle(), module);
        System.out.println(localized.getName() + ":" + (module == custom.module));
        System.out.println(localized.isLoggable(Logger.Level.INFO) + ":" + localized.isLoggable(Logger.Level.DEBUG));
        localized.log(Logger.Level.INFO, "key");
        localized.log(Logger.Level.INFO, "key", cause);
        localized.log(Logger.Level.INFO, (ResourceBundle) null, "key", (Object[]) null);
    }
}
