import java.lang.reflect.Proxy;
import java.net.MalformedURLException;
import java.net.URL;
import java.net.URLClassLoader;
import java.rmi.server.*;

@SuppressWarnings("deprecation")
public final class RmiClassLoaderProbe {
    static int initialized;
    public static final class Target {
        static { initialized++; }
        static void touch() {}
    }

    public static final class Reject extends ClassLoader {
        public Class<?> loadClass(String name) throws ClassNotFoundException {
            if (name.equals(Target.class.getName())) {
                System.out.println("try supplied loader");
                throw new ClassNotFoundException(name);
            }
            return super.loadClass(name);
        }
    }

    private static void check(String path) throws Exception {
        try {
            RMIClassLoader.loadClass(path, "java.lang.String");
            throw new AssertionError("invalid codebase");
        } catch (MalformedURLException expected) {
            System.out.println("bad path");
        }
    }

    public static void main(String[] args) throws Exception {
        System.setProperty("java.rmi.server.codebase", "file:/app/");
        String name = Target.class.getName();
        ClassLoader loader = Thread.currentThread().getContextClassLoader();
        RMIClassLoaderSpi spi = RMIClassLoader.getDefaultProviderInstance();
        System.out.println(spi == RMIClassLoader.getDefaultProviderInstance());
        System.out.println(RMIClassLoader.loadClass(name) == Target.class);
        System.out.println(RMIClassLoader.loadClass((URL) null, name) == Target.class);
        System.out.println(RMIClassLoader.loadClass(new URL("file:/local/"), name) == Target.class);
        System.out.println(spi.loadClass("file:/one/ file:/two/", name, new Reject()) == Target.class);
        System.out.println(RMIClassLoader.loadClass("", "[I", loader) == int[].class);
        System.out.println("before=" + initialized);
        Target.touch();
        System.out.println("after=" + initialized);
        System.out.println(RMIClassLoader.getClassLoader(null) == loader);
        System.out.println(RMIClassLoader.getSecurityContext(loader) == null);
        System.setProperty("java.rmi.server.codebase", "file:/changed/");
        System.out.println(spi.getClassAnnotation(Target.class));
        System.out.println(RMIClassLoader.getClassAnnotation(int[][].class));
        System.out.println(RMIClassLoader.getClassAnnotation(String[].class));
        URL[] path = {new URL("file:/one%20dir/"), new URL("file:/two.jar")};
        try (URLClassLoader child = new URLClassLoader(path, loader)) {
            Class<?> local = Proxy.getProxyClass(child, Runnable.class);
            System.out.println("child=" + (local.getClassLoader() == child));
            System.out.println(RMIClassLoader.getClassAnnotation(local));
        }
        check("missing");
        check("file:/valid/ not-a-url");
        try {
            RMIClassLoader.loadClass("not.present.Example");
            throw new AssertionError();
        } catch (ClassNotFoundException e) {
            System.out.println(e.getMessage() + "/" + e.getCause());
        }
        Class<?> proxy = RMIClassLoader.loadProxyClass(null, new String[] {"java.lang.Runnable"}, loader);
        System.out.println(Proxy.isProxyClass(proxy) + "/" + Runnable.class.isAssignableFrom(proxy));
        System.out.println(proxy == spi.loadProxyClass("", new String[] {"java.lang.Runnable"}, null));
        try {
            spi.loadProxyClass(null, new String[] {"java.lang.String"}, null);
            throw new AssertionError();
        } catch (ClassNotFoundException e) {
            System.out.println(e.getMessage() + "/" + (e.getCause() instanceof IllegalArgumentException));
        }
    }
}
