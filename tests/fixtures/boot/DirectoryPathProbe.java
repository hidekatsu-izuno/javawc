import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class DirectoryPathProbe {
    public static void main(String[] args) throws Exception {
        URLClassLoader loader = (URLClassLoader) DirectoryPathProbe.class.getClassLoader();
        System.out.println(loader.getURLs().length);
        Enumeration<URL> resources = loader.getResources("choice.txt");
        while (resources.hasMoreElements()) {
            try (InputStream input = resources.nextElement().openStream()) {
                System.out.println(input.read());
            }
        }
        System.out.println(Source.value());
    }
}
