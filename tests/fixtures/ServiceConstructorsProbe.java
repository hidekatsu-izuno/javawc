import java.net.URL;
import java.net.URLClassLoader;
import java.util.Iterator;
import java.util.ServiceConfigurationError;
import java.util.ServiceLoader;

public class ServiceConstructorsProbe {
    static void report(String stage, ServiceConfigurationError error) {
        System.out.println(stage + " " + error.getMessage());
        Throwable cause = error.getCause();
        System.out.println(cause == null ? "none" : cause.getClass().getName());
        if (cause instanceof IllegalArgumentException || cause instanceof NoSuchMethodException)
            System.out.println(cause.getMessage());
    }

    private static void check(ClassLoader loader) {
        ServiceLoader<Runnable> services = ServiceLoader.load(Runnable.class, loader);
        Descriptors.check(services);
        Iterator<Runnable> it = services.iterator();
        while (it.hasNext()) {
            try {
                it.next().run();
            } catch (ServiceConfigurationError error) {
                report("iterator", error);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 0) {
            check(ClassLoader.getSystemClassLoader());
            return;
        }
        try (URLClassLoader loader = new URLClassLoader(new URL[]{new URL(args[0])}, null)) {
            check(loader);
        }
    }
}
