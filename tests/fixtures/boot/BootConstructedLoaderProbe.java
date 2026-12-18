import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import org.springframework.boot.loader.launch.LaunchedClassLoader;
import org.springframework.boot.loader.net.protocol.jar.JarUrlClassLoader;

public class BootConstructedLoaderProbe {
    static final class Custom extends JarUrlClassLoader {
        Custom(URL[] roots, ClassLoader parent) {
            super(roots, parent);
        }
    }

    static void inspect(JarUrlClassLoader child, String type) throws Exception {
        try (child) {
            System.out.println(child.getURLs().length);
            System.out.println(child.getParent() == BootConstructedLoaderProbe.class.getClassLoader());
            System.out.println(child.findResource("marker.txt") != null);
            System.out.println(child.findResources("marker.txt").hasMoreElements());
            try (InputStream in = child.getResourceAsStream("marker.txt")) {
                System.out.println(in == null ? -1 : in.read());
            }
            try {
                Class<?> loaded = child.loadClass("sample." + type);
                System.out.println(loaded.getClassLoader() == child);
                System.out.println(loaded == child.loadClass("sample." + type));
                System.out.println(loaded == Class.forName("sample." + type));
            } catch (ClassNotFoundException ex) {
                System.out.println("missing");
            }
            String other = type.equals("App") ? "Library" : "App";
            try {
                System.out.println(child.loadClass("sample." + other).getClassLoader() == child);
            } catch (ClassNotFoundException ex) {
                System.out.println("isolated");
            }
        }
    }

    public static void main(String[] args) throws Exception {
        URLClassLoader app = (URLClassLoader) BootConstructedLoaderProbe.class.getClassLoader();
        for (URL root : app.getURLs()) {
            String type = root.toString().contains("/classes/") ? "App" : "Library";
            URL[] roots = {root};
            inspect(new LaunchedClassLoader(false, roots, null), type);
            inspect(new LaunchedClassLoader(true, null, roots, null), type);
            inspect(new Custom(roots, null), type);
        }
        inspect(new LaunchedClassLoader(false, new URL[0], null), "Library");
        inspect(new LaunchedClassLoader(false, new URL[0], app), "Library");
    }
}
