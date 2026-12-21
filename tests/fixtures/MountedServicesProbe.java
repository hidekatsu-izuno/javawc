import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Arrays;
import java.util.Collections;
import java.util.Enumeration;
import java.util.Iterator;
import java.util.ServiceConfigurationError;
import java.util.ServiceLoader;

public class MountedServicesProbe {
    private static class UnreliableLoader extends ClassLoader {
        private final String base;
        private int attempts;

        UnreliableLoader(String base) { this.base = base; }

        @Override public Enumeration<URL> getResources(String name) throws IOException {
            System.out.println("attempt " + ++attempts);
            if (attempts == 1) throw new IOException("lookup");
            if (attempts == 2) throw new IllegalStateException("unchecked");
            if (attempts == 3) throw new ServiceConfigurationError("custom error");
            return Collections.enumeration(Arrays.asList(
                    new URL(base + "absent"), getParent().getResource(name)));
        }
    }

    private static void recover(String base) {
        ClassLoader loader = new UnreliableLoader(base);
        Iterator<Runnable> it = ServiceLoader.load(Runnable.class, loader).iterator();
        for (int i = 0; i < 8; i++) {
            String stage = "hasNext";
            try {
                if (!it.hasNext()) return;
                System.out.println("pending " + it.hasNext());
                stage = "next";
                it.next().run();
            } catch (ServiceConfigurationError | IllegalStateException e) {
                System.out.println(stage + " " + e.getMessage());
                System.out.println(e.getCause() == null ? "none" : e.getCause().getClass().getName());
            }
        }
        throw new AssertionError("lookup did not recover");
    }

    public static class ParentTask implements Runnable {
        public void run() { System.out.println("parent"); }
    }

    private static class DelegatingLoader extends ClassLoader {
        DelegatingLoader(ClassLoader parent) { super(parent); }

        @Override public Enumeration<URL> getResources(String name) throws IOException {
            System.out.println("lookup " + name);
            return getParent().getResources(name);
        }
    }

    private static void inherited(String base) throws Exception {
        URL[] urls = {new URL(base + "duplicate/"), new URL(base + "provider.jar")};
        try (URLClassLoader plugins = new URLClassLoader(urls)) {
            ClassLoader loader = new DelegatingLoader(plugins);
            ServiceLoader<Runnable> services = ServiceLoader.load(Runnable.class, loader);
            System.out.println("before iteration");
            for (Runnable task : services) task.run();
            services.reload();
            for (Runnable task : services) task.run();
            Thread thread = Thread.currentThread();
            ClassLoader original = thread.getContextClassLoader();
            try {
                thread.setContextClassLoader(loader);
                for (Runnable task : ServiceLoader.load(Runnable.class)) task.run();
            } finally {
                thread.setContextClassLoader(original);
            }
        }
    }

    private static void failures(String base) throws Exception {
        URL[] roots = {new URL(base + "syntax/"), new URL(base + "name/"),
                       new URL(base + "providers/"), new URL(base + "provider.jar"),
                       new URL(base + "repeat/")};
        try (URLClassLoader loader = new URLClassLoader(roots, null)) {
            Iterator<Runnable> it = ServiceLoader.load(Runnable.class, loader).iterator();
            for (int i = 0; i < 16; i++) {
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
            throw new AssertionError("service iteration did not terminate");
        }
    }

    public static void main(String[] args) throws Exception {
        recover(args[1]);
        inherited(args[1]);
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
