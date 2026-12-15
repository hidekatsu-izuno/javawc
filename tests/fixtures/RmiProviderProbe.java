import java.net.URL;
import java.rmi.server.RMIClassLoader;
import java.rmi.server.RMIClassLoaderSpi;

public class RmiProviderProbe extends RMIClassLoaderSpi {
    private static int created;
    public RmiProviderProbe() { created++; }
    public Class<?> loadClass(String path, String name, ClassLoader loader) {
        System.out.println("load=" + path + "/" + name + "/" + (loader == null));
        return String.class;
    }
    public Class<?> loadProxyClass(String path, String[] interfaces, ClassLoader loader) {
        System.out.println("proxy=" + path + "/" + interfaces[0]);
        return Runnable.class;
    }
    public ClassLoader getClassLoader(String path) {
        System.out.println("loader=" + path);
        return null;
    }
    public String getClassAnnotation(Class<?> cl) {
        return "name=" + cl.getName();
    }

    public static class Explicit extends RmiProviderProbe {
        public String getClassAnnotation(Class<?> cl) { return "explicit"; }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        String key = "java.rmi.server.RMIClassLoaderSpi";
        if (args[0].equals("builtin")) {
            System.setProperty(key, "default");
            RmiClassLoaderProbe.main(args);
            return;
        }
        if (!args[0].equals("service")) System.setProperty(key, args[0]);
        System.out.println(RMIClassLoader.getClassAnnotation(String.class));
        System.setProperty(key, "default");
        System.out.println(RMIClassLoader.loadClass(new URL("file:/one/"), "java.lang.String") == String.class);
        System.out.println(RMIClassLoader.loadClass("java.lang.String") == String.class);
        System.out.println(RMIClassLoader.getClassLoader(null) == null);
        System.out.println(RMIClassLoader.loadProxyClass("", new String[]{"java.lang.Runnable"}, null) == Runnable.class);
        System.out.println(RMIClassLoader.getDefaultProviderInstance() instanceof RmiProviderProbe);
        System.out.println(created);
    }
}
