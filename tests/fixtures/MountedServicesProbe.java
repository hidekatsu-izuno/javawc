import java.net.URL;
import java.net.URLClassLoader;
import java.util.Iterator;
import java.util.ServiceConfigurationError;
import java.util.ServiceLoader;

public class MountedServicesProbe {
    private static void failures(String base) throws Exception {
        URL[] roots = {new URL(base + "syntax/"), new URL(base + "name/"),
                       new URL(base + "providers/"), new URL(base + "provider.jar")};
        try (URLClassLoader loader = new URLClassLoader(roots, null)) {
            Iterator<Runnable> it = ServiceLoader.load(Runnable.class, loader).iterator();
            for (int i = 0; i < 10; i++) {
                String stage = "hasNext";
                try {
                    if (!it.hasNext()) {
                        System.out.println("end");
                        return;
                    }
                    stage = "next";
                    it.next().run();
                } catch (ServiceConfigurationError e) {
                    System.out.println(stage + " " + e.getMessage().replace(base, "<base>/"));
                    System.out.println(e.getCause() == null ? "none" : e.getCause().getClass().getName());
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        failures(args[1]);
        try (URLClassLoader loader = new URLClassLoader(new URL[]{new URL(args[0])}, null)) {
            ServiceLoader<Runnable> services = ServiceLoader.load(Runnable.class, loader);
            ProviderStream.check(services);
            Iterator<Runnable> iterator = services.iterator();
            System.out.println(iterator.hasNext());
            Runnable first = iterator.next();
            first.run();
            System.out.println(first == services.iterator().next());
            System.out.println(iterator.hasNext());
            services.reload();
            System.out.println(first != services.iterator().next());
            Thread thread = Thread.currentThread();
            ClassLoader original = thread.getContextClassLoader();
            try {
                thread.setContextClassLoader(loader);
                ServiceLoader<Runnable> byContext = ServiceLoader.load(Runnable.class);
                thread.setContextClassLoader(original);
                byContext.iterator().next().run();
            } finally {
                thread.setContextClassLoader(original);
            }
        }
    }
}
