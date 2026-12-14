import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class LoaderManifestProbe {
    static class Child extends URLClassLoader {
        Child(URL... roots) { super(roots, null); }
        void append(URL root) { addURL(root); }
    }

    static URL root(String marker) throws Exception {
        URL url = LoaderManifestProbe.class.getResource("/" + marker);
        return ((JarURLConnection) url.openConnection()).getJarFileURL();
    }

    static void scan(Child loader) throws Exception {
        System.out.println("roots=" + loader.getURLs().length);
        Enumeration<URL> urls = loader.findResources("shared.txt");
        while (urls.hasMoreElements()) {
            try (InputStream in = urls.nextElement().openStream()) {
                System.out.print((char) in.read());
            }
        }
        System.out.println();
        System.out.println(loader.findResource("missing.txt") == null);
    }

    public static void main(String[] args) throws Exception {
        URL self = root("LoaderManifestProbe.class");
        URL a = root("first.txt");
        URL b = root("last.txt");
        try (Child loader = new Child(self)) {
            scan(loader);
            try (InputStream in = loader.getResourceAsStream("dir-only.txt")) {
                System.out.println(in == null ? -1 : in.read());
            }
            Class<?> type = Class.forName("payload.Message", true, loader);
            System.out.println(type.getClassLoader() == loader);
        }
        try (Child loader = new Child(b, a, b)) {
            scan(loader);
            loader.append(self);
            scan(loader);
        }
        try (Child loader = new Child(a)) {
            scan(loader);
            System.out.println(loader.findResource("last.txt") == null);
        }
    }
}
