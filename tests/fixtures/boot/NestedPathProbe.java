import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class NestedPathProbe {
    public static void main(String[] args) throws Exception {
        URLClassLoader loader = (URLClassLoader) NestedPathProbe.class.getClassLoader();
        System.out.println(loader.getURLs().length);
        System.out.println(Source.value());
        Enumeration<URL> resources = loader.getResources("choice.txt");
        while (resources.hasMoreElements()) {
            URL resource = resources.nextElement();
            try (InputStream input = resource.openStream()) {
                System.out.println(input.read());
            }
            JarURLConnection connection = (JarURLConnection) resource.openConnection();
            System.out.println(connection.getEntryName());
            var file = connection.getJarFile();
            try (InputStream input = file.getInputStream(file.getJarEntry("choice.txt"))) {
                System.out.println(input.read());
            }
        }
        URL physical = loader.getResource("META-INF/versions/21/choice.txt");
        if (physical != null) {
            JarURLConnection connection = (JarURLConnection) physical.openConnection();
            System.out.println(connection.getEntryName());
            try (InputStream input = connection.getInputStream()) {
                System.out.println(input.read());
            }
        }
        try (InputStream input = loader.getResourceAsStream("extras/choice.txt")) {
            System.out.println(input.read());
        }
    }
}
