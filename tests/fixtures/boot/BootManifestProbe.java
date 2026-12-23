import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class BootManifestProbe {
    public static void main(String[] args) throws Exception {
        URLClassLoader loader = (URLClassLoader) BootManifestProbe.class.getClassLoader();
        System.out.println(loader.getURLs().length);
        System.out.println(Selection.value());
        System.out.println(Indirect.value());
        System.out.println(Indirect.class.getClassLoader() == loader);
        System.out.println(loader.getParent().getResource("indirect.txt") == null);
        System.out.println(QueryEntry.value());
        URL query = loader.getResource("query.txt");
        System.out.println(query != null);
        try (InputStream stream = loader.getResourceAsStream("query.txt")) {
            System.out.println(stream == null ? -1 : stream.read());
        }
        try {
            query.openConnection();
            System.out.println("connected");
        } catch (java.net.MalformedURLException expected) {
            System.out.println("malformed connection");
        }
        try (InputStream stream = query.openStream()) {
            System.out.println(stream.read());
        } catch (java.net.MalformedURLException expected) {
            System.out.println("malformed");
        }
        Enumeration<URL> resources = loader.getResources("order.txt");
        while (resources.hasMoreElements()) {
            try (InputStream input = resources.nextElement().openStream()) {
                System.out.println(input.read());
            }
        }
    }
}
