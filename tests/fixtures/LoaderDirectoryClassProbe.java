import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;

public class LoaderDirectoryClassProbe {
    public static void main(String[] args) throws Exception {
        URL root = ClassLoader.getSystemResource("anchor.txt");
        Class<?> first = load(new URL(root, "./"));
        Class<?> second = load(new URL(root, "child%20dir/"));
        System.out.println(first != second);
        URL self = LoaderDirectoryClassProbe.class.getResource("LoaderDirectoryClassProbe.class");
        URL app = ((JarURLConnection) self.openConnection()).getJarFileURL();
        try (URLClassLoader loader = new URLClassLoader(new URL[]{app}, null)) {
            Class<?> linked = Class.forName("payload.Message", true, loader);
            System.out.println(linked != first && linked != second);
            URL origin = linked.getProtectionDomain().getCodeSource().getLocation();
            System.out.println(origin.equals(new URL(root, "./")));
        }
    }

    private static Class<?> load(URL base) throws Exception {
        URL empty = new URL(base, "missing/");
        try (URLClassLoader loader = new URLClassLoader(new URL[]{empty, base}, null)) {
            try (InputStream in = loader.getResourceAsStream("payload/Message.class")) {
                System.out.println(in.read());
            }
            Class<?> c = Class.forName("payload.Message", true, loader);
            System.out.println(c.getClassLoader() == loader);
            System.out.println(c.getProtectionDomain().getCodeSource().getLocation().equals(base));
            System.out.println(c.getPackage().getName());
            System.out.println(loader.loadClass("payload.Message") == c);
            return c;
        }
    }
}
