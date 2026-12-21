import java.util.ServiceConfigurationError;
import java.util.ServiceLoader;

public class BootServiceProbe {
    public interface Plugin { String id(); }
    public interface ChildOnly { String id(); }
    public static class Parent implements Plugin {
        public String id() { return "parent"; }
    }
    public static class App implements Plugin {
        public String id() { return "app"; }
    }
    public static class First implements Plugin, ChildOnly {
        public String id() { return "first"; }
    }
    public static class Last implements Plugin {
        public String id() { return "last"; }
    }

    private static void print(String scope, ServiceLoader<Plugin> providers) {
        for (Plugin provider : providers) {
            boolean parent = provider.getClass().getClassLoader() == ClassLoader.getSystemClassLoader();
            System.out.println(scope + "/" + provider.id() + "/" + parent);
        }
    }

    public static void main(String[] args) {
        ClassLoader system = ClassLoader.getSystemClassLoader();
        print("system", ServiceLoader.load(Plugin.class, system));
        print("context", ServiceLoader.load(Plugin.class));
        try {
            ServiceLoader.load(ChildOnly.class, system).iterator().next();
            throw new AssertionError("Nested implementation leaked to parent");
        } catch (ServiceConfigurationError expected) {
            System.out.println("hidden");
        }
        System.out.println(ServiceLoader.load(ChildOnly.class).iterator().next().id());
    }
}
