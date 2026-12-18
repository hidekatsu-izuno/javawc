package probe;

import java.net.URL;
import java.net.URLClassLoader;
import java.util.Iterator;
import java.util.ServiceLoader;

public class MixedServicesProbe {
    private static void check(URL plugin, ClassLoader parent) throws Exception {
        try (URLClassLoader child = new URLClassLoader(new URL[]{plugin}, parent)) {
            ServiceLoader<Runnable> services = ServiceLoader.load(Runnable.class, child);
            Iterator<ServiceLoader.Provider<Runnable>> types = services.stream().iterator();
            while (types.hasNext()) {
                ServiceLoader.Provider<Runnable> provider = types.next();
                System.out.println(provider.type().getName());
                provider.get().run();
            }
            for (Runnable task : services) task.run();
            services.reload();
            services.findFirst().get().run();
        }
    }

    public static void main(String[] args) throws Exception {
        URL plugin = new URL(args[0]);
        check(plugin, ClassLoader.getSystemClassLoader());
        try (URLClassLoader intermediate = new URLClassLoader(new URL[0])) {
            check(plugin, intermediate);
        }
        check(plugin, ClassLoader.getPlatformClassLoader());
        check(plugin, null);
    }
}
