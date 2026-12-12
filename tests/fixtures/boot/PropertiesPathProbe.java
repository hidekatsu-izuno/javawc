import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class PropertiesPathProbe {
    public static void main(String[] args) throws Exception {
        URLClassLoader loader = (URLClassLoader) PropertiesPathProbe.class.getClassLoader();
        System.out.println(loader.getURLs().length);
        System.out.println(Source.value());
        Enumeration<URL> resources = loader.getResources("choice.txt");
        while (resources.hasMoreElements()) {
            try (InputStream in = resources.nextElement().openStream()) {
                System.out.println(in.read());
            }
        }
        try (InputStream in = loader.getResourceAsStream("extras/choice.txt")) {
            System.out.println(in.read());
        }
    }
}
