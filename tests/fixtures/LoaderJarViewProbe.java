import java.io.InputStream;
import java.net.JarURLConnection;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Enumeration;

public class LoaderJarViewProbe {
    private static void show(URL url) throws Exception {
        if (url == null) {
            System.out.println("absent");
            return;
        }
        JarURLConnection connection = (JarURLConnection) url.openConnection();
        try (InputStream in = connection.getInputStream()) {
            System.out.println(connection.getEntryName() + " " + url.getRef() + " " + in.read());
        }
    }

    public static void main(String[] args) throws Exception {
        // JarFile captures these settings when the launcher opens the main JAR.
        // Neither a new loader nor a new JarURLConnection should reread them.
        if (args.length > 2) {
            System.setProperty("jdk.util.jar.version", "8");
            System.setProperty("jdk.util.jar.enableMultiRelease", args[2]);
        }
        URL first = new URL(args[0]);
        URL second = new URL(args[1]);
        // A plain jar: URL and the loader must not pollute each other's cached view.
        URL plain = new URL("jar:" + args[0] + "!/data.txt");
        show(plain);
        try (URLClassLoader loader = new URLClassLoader(new URL[]{first, second}, null)) {
            show(loader.findResource("data.txt"));
            show(loader.findResource("only.txt"));
            show(loader.findResource("fallback.txt"));
            show(loader.findResource("too-old.txt"));
            show(loader.findResource("folder/new name%20#runtime.txt"));
            show(loader.findResource("META-INF/versions/17/data.txt"));
            show(loader.findResource("META-INF/info"));
            Enumeration<URL> urls = loader.findResources("data.txt");
            while (urls.hasMoreElements()) show(urls.nextElement());
            Class.forName("payload.Choice", true, loader);
        }
        show(plain);
    }
}
