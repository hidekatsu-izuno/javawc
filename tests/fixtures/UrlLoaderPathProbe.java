import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class UrlLoaderPathProbe {
    private static final String FILE = "item #1+.txt";

    private static void read(URL url) throws Exception {
        if (url == null) {
            System.out.println("missing");
            return;
        }
        JarURLConnection connection = (JarURLConnection) url.openConnection();
        try (InputStream in = connection.getInputStream()) {
            System.out.println(connection.getEntryName() + " " + in.read());
        }
    }

    public static void main(String[] args) throws Exception {
        // Java 8 extension JARs can precede the application manifest.
        URL self = UrlLoaderPathProbe.class.getResource("UrlLoaderPathProbe.class");
        URL root = new URL(self, "./");
        URL malformed = new URL(root, "bad%xx/");
        URL first = new URL(root, "space%20+%20%E6%97%A5%E6%9C%AC/");
        URL second = new URL(root, "space%2520/");
        URL third = new URL(root, "plus%2b/");
        try (URLClassLoader loader = URLClassLoader.newInstance(
                new URL[]{malformed, first, second, third, first}, null)) {
            read(loader.findResource(FILE));
            Enumeration<URL> matches = loader.findResources(FILE);
            while (matches.hasMoreElements()) read(matches.nextElement());
            read(loader.findResource("literal%20.txt"));
            read(loader.findResource("absent"));
            read(loader.findResource("./" + FILE));
            read(loader.findResource("child/../" + FILE));
            read(loader.findResource("../plus+/literal%20.txt"));
            read(loader.findResource("/plus+/literal%20.txt"));
            read(loader.findResource("../../plus+/literal%20.txt"));
            read(loader.findResource("../space + 日本/" + FILE));
            read(loader.findResource("../space%20/" + FILE));
            read(loader.findResource("../plus+/missing.txt"));
            try (InputStream input = loader.getResourceAsStream("../plus+/literal%20.txt")) {
                System.out.println(input.read());
            }
            // Different roots resolve to the same entry. The repeated first
            // root is searched only once.
            Enumeration<URL> relative = loader.findResources("../plus+/" + FILE);
            while (relative.hasMoreElements()) read(relative.nextElement());
        }
    }
}
