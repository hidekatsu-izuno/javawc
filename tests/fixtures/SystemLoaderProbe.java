import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.net.URL;
import java.util.Enumeration;

public class SystemLoaderProbe {
    public static final class Loader extends ClassLoader {
        public Loader(ClassLoader parent) {
            super(parent);
            System.out.println("parent=" + (parent == Loader.class.getClassLoader()));
            System.out.println(System.getProperty("java.system.class.loader"));
            try {
                ClassLoader.getSystemClassLoader();
            } catch (IllegalStateException expected) {
                System.out.println("recursive");
            }
        }
        public Class<?> loadClass(String name) throws ClassNotFoundException {
            if ("SystemLoaderProbe".equals(name) || "SystemLoaderAgent".equals(name)) System.out.println("lookup=" + name);
            return super.loadClass(name);
        }
        public URL getResource(String name) {
            return super.getResource("alias".equals(name) ? "data.bin" : name);
        }
        public Enumeration<URL> getResources(String name) throws java.io.IOException {
            return super.getResources("alias".equals(name) ? "data.bin" : name);
        }
        public InputStream getResourceAsStream(String name) {
            if ("alias".equals(name)) return new ByteArrayInputStream(new byte[]{99});
            return super.getResourceAsStream(name);
        }
    }
    static final class Child extends ClassLoader {
        Class<?> system(String name) throws ClassNotFoundException {
            return findSystemClass(name);
        }
    }
    static {
        System.out.println("init=" + (Thread.currentThread().getContextClassLoader()
                == ClassLoader.getSystemClassLoader()));
    }
    public static void main(String[] args) throws Exception {
        ClassLoader loader = ClassLoader.getSystemClassLoader();
        System.out.println("main-property=" + System.getProperty("java.system.class.loader"));
        System.out.println(loader.getClass().getName());
        System.out.println(loader.getParent() == SystemLoaderProbe.class.getClassLoader());
        System.out.println(loader.getParent().getResource("alias") == null);
        System.out.println(loader.getResourceAsStream("alias").read());
        System.out.println(ClassLoader.getSystemResourceAsStream("alias").read());
        System.out.println(ClassLoader.getSystemResource("alias").openStream().read());
        Enumeration<URL> entries = ClassLoader.getSystemResources("alias");
        System.out.println(entries.nextElement().openStream().read());
        System.out.println(entries.hasMoreElements());
        Child child = new Child();
        System.out.println(child.getParent() == loader);
        System.out.println(child.system("SystemLoaderProbe") == SystemLoaderProbe.class);
        System.clearProperty("java.system.class.loader");
        System.out.println(loader == ClassLoader.getSystemClassLoader());
    }
}
