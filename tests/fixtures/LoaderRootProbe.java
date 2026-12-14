import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class LoaderRootProbe {
    public static void main(String[] args) throws Exception {
        try {
            new URL("nested:/deployment/!BOOT-INF/lib/child.jar");
            System.out.println("unexpected nested protocol");
        } catch (java.net.MalformedURLException expected) {
            System.out.println(expected.getMessage());
        }
        URL root = ClassLoader.getSystemResource("settings/");
        for (String spec : new String[]{"dir%20name/", "dir name/", "%64ir%20name/",
                                        "dir%20name/#section", "dir%20name/?version=1"}) {
            URL base = new URL(root, spec);
            try (URLClassLoader loader = new URLClassLoader(new URL[]{base}, null)) {
                System.out.println(spec);
                for (String name : new String[]{"value.txt", "../outside.txt", "/value.txt",
                                                "name%20.txt", "hash#.txt", "./value.txt"}) {
                    Enumeration<URL> urls = loader.findResources(name);
                    int count = 0;
                    while (urls.hasMoreElements()) {
                        urls.nextElement();
                        count++;
                    }
                    try (InputStream in = loader.getResourceAsStream(name)) {
                        System.out.println(name + " " + count + " " + (in == null ? -1 : in.read()));
                    }
                }
            }
        }
    }
}
