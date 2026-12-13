import java.io.*;
import java.net.*;
import java.util.Enumeration;

public class UrlLoaderOverrideProbe {
    public static class First {}
    public static class Second {}

    static class Child extends URLClassLoader {
        Child(URL root) { super(new URL[] {root}, null); }

        public URL findResource(String path) {
            System.out.println("single " + path);
            return super.findResource(path);
        }

        public Enumeration<URL> findResources(String path) throws IOException {
            System.out.println("many " + path);
            return super.findResources(path);
        }

        protected Class<?> findClass(String name) throws ClassNotFoundException {
            System.out.println("define " + name);
            return super.findClass(name);
        }

        InputStream open(String path) {
            return getResourceAsStream(path);
        }

        public void close() throws IOException {
            System.out.println("close");
            System.out.println(super.findResource("META-INF/MANIFEST.MF") != null);
            super.close();
        }
    }

    public static void main(String[] args) throws Exception {
        URL self = UrlLoaderOverrideProbe.class.getResource("UrlLoaderOverrideProbe.class");
        URL root = new URL(self, "./");
        URLClassLoader child = new Child(root);
        Class<?> type = child.loadClass("UrlLoaderOverrideProbe$First");
        URLClassLoader loader = (URLClassLoader) type.getClassLoader();
        System.out.println(loader == child);
        String path = "META-INF/MANIFEST.MF";
        System.out.println(loader.findResource(path) != null);
        System.out.println(loader.findResources(path).hasMoreElements());
        System.out.println(loader.loadClass("UrlLoaderOverrideProbe$Second").getClassLoader() == child);
        try (InputStream input = ((Child) loader).open(path)) {
            System.out.println(input.read());
        }
        ((Closeable) loader).close();
        System.out.println(loader.findResource(path) == null);
    }
}
