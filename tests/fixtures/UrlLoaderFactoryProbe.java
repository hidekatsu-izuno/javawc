import java.net.URL;
import java.net.URLClassLoader;

public class UrlLoaderFactoryProbe {
    public static void main(String[] args) throws Exception {
        String name = "META-INF/MANIFEST.MF";
        // Java 8 extension JARs can precede the application manifest.
        URL self = UrlLoaderFactoryProbe.class.getResource("UrlLoaderFactoryProbe.class");
        URL root = new URL(self, "./");
        URL[] path = {root};
        try (URLClassLoader normal = URLClassLoader.newInstance(new URL[0]);
             URLClassLoader child = URLClassLoader.newInstance(new URL[0], normal);
             URLClassLoader isolated = URLClassLoader.newInstance(path, null)) {
            System.out.println(normal.getClass().getName());
            System.out.println(isolated.getClass().getModifiers());
            System.out.println(normal.getParent() == ClassLoader.getSystemClassLoader());
            System.out.println(child.getParent() == normal);
            System.out.println(isolated.getParent() == null);
            path[0] = null;
            isolated.getURLs()[0] = null;
            System.out.println(isolated.getURLs()[0] == root);
            System.out.println(child.getResource(name) != null);
            System.out.println(isolated.findResource(name) != null);
            try (java.io.InputStream stream = isolated.getResourceAsStream(name)) {
                System.out.println(stream.read());
            }
            isolated.close();
            System.out.println(isolated.findResource(name) == null);
        }
        URL directory = new URL(root, "META-INF/");
        try (URLClassLoader scoped = URLClassLoader.newInstance(new URL[]{directory}, null)) {
            System.out.println(scoped.findResource(name) == null);
            System.out.println(scoped.findResource("MANIFEST.MF") != null);
            System.out.println(scoped.findResources("MANIFEST.MF").hasMoreElements());
        }
        try {
            URLClassLoader.newInstance(null);
        } catch (NullPointerException expected) {
            System.out.println("null path");
        }
        try (URLClassLoader loader = URLClassLoader.newInstance(new URL[]{null}, null)) {
            System.out.println(loader.getURLs().length);
        } catch (NullPointerException expected) {
            System.out.println("null entry");
        }
        try {
            System.out.println(Class.forName("java.net.FactoryURLClassLoader").getName());
        } catch (ClassNotFoundException expected) {
            System.out.println("no factory subclass");
        }
    }
}
